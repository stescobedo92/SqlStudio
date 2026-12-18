using System.Diagnostics;
using System.Text;
using System.Text.Json;

// Delegate authentication and model calls to the user's official, unmodified
// local clients. Never read auth files, tokens, login URLs or account details.
static class Subscriptions
{
    const string Ready = "ready", Missing = "missing", SignedOut = "signedout";
    sealed record Result(int Exit, string Output, string Error);

    static bool Codex(Request r) => r.Provider switch
    {
        "codex" => true,
        "claude-code" => false,
        _ => throw new ArgumentException("Unknown client.")
    };

    static string? Locate(bool codex)
    {
        var binary = (codex ? "codex" : "claude") + (OperatingSystem.IsWindows() ? ".exe" : "");
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var paths = (Environment.GetEnvironmentVariable("PATH") ?? "").Split(Path.PathSeparator)
            .Select(p => p.Trim('"')).Where(Path.IsPathFullyQualified).ToList();
        paths.Add(Path.Combine(home, ".local", "bin"));
        paths.Add(Path.Combine(home, ".cargo", "bin"));
        if (!OperatingSystem.IsWindows()) paths.AddRange(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]);
        foreach (string dir in paths)
        {
            var path = Path.Combine(dir, binary);
            if (File.Exists(path)) return path;
            // npm on Windows can expose only a .cmd shim. Invoke the native
            // executable directly instead of asking cmd.exe to interpret it.
            if (OperatingSystem.IsWindows() && codex && File.Exists(Path.Combine(dir, "codex.cmd")))
            {
                var arch = System.Runtime.InteropServices.RuntimeInformation.OSArchitecture ==
                    System.Runtime.InteropServices.Architecture.Arm64 ? "arm64" : "x64";
                var triple = arch == "arm64" ? "aarch64-pc-windows-msvc" : "x86_64-pc-windows-msvc";
                var scope = Path.Combine(dir, "node_modules", "@openai");
                foreach (var root in new[] { scope, Path.Combine(scope, "codex", "node_modules", "@openai") })
                {
                    var native = Path.Combine(root, "codex-win32-" + arch, "vendor", triple, "codex", "codex.exe");
                    if (File.Exists(native)) return native;
                }
            }
        }
        return null;
    }

    static async Task<string> ReadBounded(StreamReader stream, int limit, CancellationTokenSource lifetime)
    {
        char[] buffer = new char[4096];
        var text = new StringBuilder();
        while (await stream.ReadAsync(buffer, lifetime.Token) is int n && n > 0)
        {
            if (text.Length + n > limit)
            {
                // Stop the producer as well, otherwise its next write could block on a full pipe.
                lifetime.Cancel();
                throw new InvalidDataException("Client output exceeded the size limit.");
            }
            text.Append(buffer, 0, n);
        }
        return text.ToString();
    }

    static async Task<Result> Run(string path, string[] args, string? prompt, int seconds, CancellationToken token, Action<string>? receive = null)
    {
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
        timeout.CancelAfter(TimeSpan.FromSeconds(seconds));
        var ct = timeout.Token;
        ct.ThrowIfCancellationRequested();
        var temp = Directory.CreateTempSubdirectory("sql-studio-agent-");
        try
        {
            var info = new ProcessStartInfo(path)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                WorkingDirectory = temp.FullName,
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                StandardInputEncoding = new UTF8Encoding(false),
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8
            };
            foreach (var arg in args) info.ArgumentList.Add(arg);
            // This path is always a subscription request. API modes have separate
            // endpoints. Never accidentally bill an ambient key or cloud provider.
            foreach (var key in info.Environment.Keys.ToArray())
            {
                if (key.StartsWith("OPENAI_", StringComparison.OrdinalIgnoreCase) ||
                    key.StartsWith("ANTHROPIC_", StringComparison.OrdinalIgnoreCase) ||
                    key.StartsWith("CLAUDE_CODE_USE_", StringComparison.OrdinalIgnoreCase) ||
                    key is "CODEX_API_KEY" or "CODEX_ACCESS_TOKEN" or "CLAUDE_CODE_OAUTH_TOKEN" or
                        "CLAUDECODE" or "CODEX_THREAD_ID" or "SQLSTUDIO_TEST_LOCAL_PASSWORD" or "GITHUB_TOKEN" or "GH_TOKEN")
                    info.Environment.Remove(key);
            }
            using var process = Process.Start(info) ?? throw new IOException("Could not launch the client.");
            using var cancel = ct.Register(() =>
            {
                try { if (!process.HasExited) process.Kill(entireProcessTree: true); }
                catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception) { }
            });
            async Task<string> ReadOutput()
            {
                if (receive is null) return await ReadBounded(process.StandardOutput, 2_097_152, timeout);
                try
                {
                    await ChatStream.ReadLines(process.StandardOutput, receive, ct);
                    return "";
                }
                catch
                {
                    timeout.Cancel();
                    throw;
                }
            }
            var stdout = ReadOutput();
            var stderr = ReadBounded(process.StandardError, 262_144, timeout);
            try
            {
                if (prompt != null) await process.StandardInput.WriteAsync(prompt.AsMemory(), ct);
                process.StandardInput.Close();
                await process.WaitForExitAsync(ct);
                return new Result(process.ExitCode, await stdout, await stderr);
            }
            finally
            {
                if (!process.HasExited) timeout.Cancel();
                // Observe both pipes, including cancellation and early exit during a write.
                await Task.WhenAll(stdout, stderr);
            }
        }
        finally
        {
            // Avoid following any paths created by the vendor's client.
            try { temp.Delete(); } catch (IOException) { }
        }
    }

    static bool SignedIn(bool codex, Result r)
    {
        if (r.Exit != 0) return false;
        if (codex) return (r.Output + "\n" + r.Error).Split('\n')
            .Any(line => line.Trim().StartsWith("Logged in using ChatGPT", StringComparison.OrdinalIgnoreCase));
        using var status = JsonDocument.Parse(r.Output);
        var root = status.RootElement;
        return root.TryGetProperty("loggedIn", out var active) && active.ValueKind == JsonValueKind.True &&
            root.TryGetProperty("authMethod", out var method) && method.GetString() == "claude.ai" &&
            (!root.TryGetProperty("apiProvider", out var provider) || provider.GetString() == "firstParty");
    }

    static async Task<bool> Check(string path, bool codex, CancellationToken token) =>
        SignedIn(codex, await Run(path, codex ? ["login", "status"] : ["auth", "status", "--json"], null, 20, token));

    public static async Task<string> Account(Request r, CancellationToken token)
    {
        bool codex = Codex(r);
        if (r.Action == "guide")
        {
            string url = codex ? "https://developers.openai.com/codex/cli/" : "https://code.claude.com/docs/en/setup";
            using var browser = Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
            return Missing;
        }
        var path = Locate(codex);
        if (path == null) return Missing;
        try
        {
            if (await Check(path, codex, token)) return Ready;
            if (r.Action != "login") return SignedOut;
            var signIn = await Run(path, codex ? ["login"] : ["auth", "login", "--claudeai"], null, 300, token);
            return signIn.Exit == 0 && await Check(path, codex, token) ? Ready : SignedOut;
        }
        catch (Exception) when (!token.IsCancellationRequested) { return "failed"; }
    }

    static string[] Arguments(bool codex, string? model)
    {
        List<string> args = codex
            ? ["exec","--ephemeral","--ignore-user-config","--ignore-rules","--skip-git-repo-check",
               "--no-subagents","--sandbox","read-only","--json","--color","never",
               "-c","web_search=\"disabled\"","-c","forced_login_method=\"chatgpt\"",
               "--disable","shell_tool","--disable","unified_exec","--disable","shell_snapshot",
               "--disable","apps","--disable","plugins","--disable","hooks",
               "--disable","computer_use","--disable","image_generation"]
            : ["-p","--output-format","stream-json","--verbose","--include-partial-messages","--tools","","--strict-mcp-config",
               "--setting-sources","","--settings","{\"disableAllHooks\":true}",
               "--disable-slash-commands","--no-session-persistence","--permission-mode","dontAsk"];
        if (!string.IsNullOrWhiteSpace(model) && model != "auto")
        {
            if (model.Length > 128 || !char.IsAsciiLetterOrDigit(model[0]) ||
                model.Any(c => !char.IsAsciiLetterOrDigit(c) && !"._-".Contains(c)))
                throw new ArgumentException("Invalid model ID.");
            args.Add("--model");
            args.Add(model);
        }
        if (codex) args.Add("-");
        return args.ToArray();
    }

    public static async Task<(string, string?)> Chat(Request r, ChatStream stream, CancellationToken token)
    {
        bool codex = Codex(r);
        stream.Phase("checking");
        string? path = Locate(codex);
        if (path == null) return (Missing, null);
        try
        {
            if (!await Check(path, codex, token)) return (SignedOut, null);
            if (r.Messages is not { Length: > 0 and <= 11 } || r.Messages[^1].Role != "user" ||
                r.Messages.Any(m => m.Role is not ("user" or "assistant")) ||
                r.Messages.Sum(m => (long)m.Content.Length) > 96_000 || r.Context?.Length > 32_800)
                throw new InvalidDataException();
            string prompt = Assistant.Instructions(r) + "\nDo not run native tools or access files. Respond to the last user message in this JSON.\n" +
                JsonSerializer.Serialize(new { conversation = r.Messages, sqlContext = r.Context });
            stream.Phase("starting");
            var response = await Run(path, Arguments(codex, r.Model), prompt, 180, token,
                line => stream.ClientLine(codex, line));
            if (response.Exit == 0) stream.CheckCompletion(r.Language == "es");
            string? answer = response.Exit == 0 ? stream.Answer : null;
            if (!string.IsNullOrWhiteSpace(answer) && answer.Length <= 128_000) return (Ready, answer);
            if (!await Check(path, codex, token)) return (SignedOut, null);
        }
        catch (IncompleteReplyException) { throw; }
        catch (JsonException) when (!token.IsCancellationRequested)
        {
            throw new IncompleteReplyException(r.Language == "es"
                ? "El cliente interrumpió la respuesta." : "The client stream was interrupted.");
        }
        catch (OperationCanceledException) when (!token.IsCancellationRequested)
        {
            throw new IncompleteReplyException(r.Language == "es"
                ? "El cliente de IA superó el tiempo de espera." : "The AI client timed out.");
        }
        catch (Exception) when (!token.IsCancellationRequested) { /* Never expose vendor stderr or account data. */ }
        throw new InvalidOperationException(r.Language == "es"
            ? "Revisa la sesión, el modelo y la cuota en el cliente oficial. No se usó una clave API."
            : "Check sign-in, model and limits in the official client. No API key was used.");
    }

    static bool CheckEvents()
    {
        var events = new List<ChatActivity>();
        var codex = new ChatStream(events.Add);
        codex.ClientLine(true, """{"type":"turn.started"}""");
        codex.ClientLine(true, """{"type":"item.completed","item":{"type":"reasoning","text":"private"}}""");
        codex.ClientLine(true, """{"type":"item.completed","item":{"type":"agent_message","text":"OK"}}""");
        if (codex.Answer != null) return false;
        codex.ClientLine(true, """{"type":"turn.completed"}""");
        if (codex.Answer != "OK") return false;
        codex.ClientLine(true, """{"type":"turn.failed"}""");
        if (codex.Answer != null) return false;
        var cutoff = new ChatStream(null);
        cutoff.ClientLine(false, """{"type":"result","stop_reason":"max_tokens","result":"SELECT 1","is_error":false}""");
        if (cutoff.Answer != null) return false;
        try { cutoff.CheckCompletion(false); return false; }
        catch (IncompleteReplyException) { }
        var claude = new ChatStream(events.Add);
        claude.ClientLine(false, """{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"thinking"}}}""");
        claude.ClientLine(false, """{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"private"}}}""");
        claude.ClientLine(false, """{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"vis"}}}""");
        if (claude.Answer != null) return false;
        claude.ClientLine(false, """{"type":"result","is_error":false,"result":"visible"}""");
        if (claude.Answer != "visible") return false;
        claude.ClientLine(false, """{"type":"result","is_error":true,"result":"private"}""");
        return claude.Answer == null && events.Select(e => e.Phase).SequenceEqual(["processing","writing","thinking","writing"])
            && string.Concat(events.Select(e => e.Text)) == "OKvis";
    }

    // Offline protocol checks. Never start a user's client during package tests.
    public static void CheckProtocol()
    {
        if (!SignedIn(true, new(0, "", "Logged in using ChatGPT\n")) ||
            SignedIn(true, new(0, "Logged in using an API key", "")) ||
            SignedIn(true, new(1, "Logged in using ChatGPT", "")) ||
            !SignedIn(false, new(0, """{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty"}""", "")) ||
            SignedIn(false, new(0, """{"loggedIn":true,"authMethod":"api_key"}""", "")) ||
            SignedIn(false, new(0, """{"loggedIn":false,"authMethod":"claude.ai"}""", "")) ||
            SignedIn(false, new(0, """{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"bedrock"}""", "")) ||
            !CheckEvents())
            throw new InvalidDataException("Invalid local client protocol.");
    }
}
