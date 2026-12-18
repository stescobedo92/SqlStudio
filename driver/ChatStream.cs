using System.Text;
using System.Text.Json;

// A narrow, public event contract. Neither vendor JSON nor private model
// reasoning, tool arguments, usage, identifiers or log messages cross the pipe.
sealed record ChatActivity(string Phase, string? Text = null, Grid? Grid = null);

// Only a fresh, complete response can be used as a tool call. A broken stream
// never becomes a request by appending more text to its partial SQL.
sealed class IncompleteReplyException(string message) : IOException(message);

sealed class ChatStream(Action<ChatActivity>? publish)
{
    readonly StringBuilder answer = new();
    string? phase;
    bool failed, complete, interrupted, stopped;

    public void Phase(string name)
    {
        if (phase == name) return;
        phase = name;
        publish?.Invoke(new(name));
    }

    void Append(string? text)
    {
        if (string.IsNullOrEmpty(text)) return;
        if (answer.Length + text.Length > 128_000) throw new InvalidDataException();
        answer.Append(text);
        phase = "writing";
        publish?.Invoke(new(phase, text));
    }

    public string? Answer => !failed && !interrupted && complete && answer.Length is > 0 and <= 128_000
        ? answer.ToString() : null;

    public void CheckCompletion(bool spanish)
    {
        if (!failed && (interrupted || !complete || string.IsNullOrWhiteSpace(Answer)))
            throw new IncompleteReplyException(spanish
                ? "El proveedor interrumpió la respuesta. Se descartó el SQL incompleto."
                : "The provider cut the response short. Incomplete SQL was discarded.");
    }

    void FinishReason(string? reason)
    {
        switch (reason)
        {
            case "max_tokens": case "length": case "model_context_window_exceeded": case "pause_turn":
                interrupted = true;
                break;
            case "stop": case "end_turn": case "stop_sequence":
                stopped = true;
                break;
            case null: break;
            default: failed = true; break;
        }
    }

    static string? Field(JsonElement value, string name) =>
        value.ValueKind == JsonValueKind.Object && value.TryGetProperty(name, out var field) &&
        field.ValueKind == JsonValueKind.String ? field.GetString() : null;

    // Codex reports a complete public message per item. Claude Code emits
    // incremental message events and a canonical result after the last block.
    public void ClientLine(bool codex, string line)
    {
        if (string.IsNullOrWhiteSpace(line)) return;
        using var json = JsonDocument.Parse(line);
        var root = json.RootElement;
        string? type = Field(root, "type");
        if (codex)
        {
            switch (type)
            {
                case "thread.started": Phase("connected"); break;
                case "turn.started": Phase("processing"); break;
                case "item.started":
                    var item = root.GetProperty("item");
                    if (Field(item, "type") == "reasoning") Phase("thinking");
                    if (Field(item, "type") == "agent_message") Phase("writing");
                    break;
                case "item.completed":
                    var done = root.GetProperty("item");
                    if (Field(done, "type") == "agent_message")
                    {
                        answer.Clear();
                        Append(Field(done, "text"));
                    }
                    break;
                case "turn.completed": complete = true; break;
                case "turn.failed": failed = true; break;
            }
        }
        else if (type == "system" && Field(root, "subtype") == "init") Phase("connected");
        else if (type == "stream_event") ClaudeEvent(root.GetProperty("event"));
        else if (type == "result")
        {
            failed |= root.TryGetProperty("is_error", out var error) && error.ValueKind == JsonValueKind.True;
            FinishReason(Field(root, "stop_reason"));
            string? result = Field(root, "result");
            answer.Clear();
            if (!failed && result is { Length: <= 128_000 }) answer.Append(result);
            complete = true;
        }
    }

    void ClaudeEvent(JsonElement evt)
    {
        switch (Field(evt, "type"))
        {
            case "message_start": Phase("processing"); break;
            case "content_block_start":
                var block = evt.GetProperty("content_block");
                if (Field(block, "type") == "thinking") Phase("thinking");
                if (Field(block, "type") == "text") Append(Field(block, "text"));
                break;
            case "content_block_delta":
                var delta = evt.GetProperty("delta");
                if (Field(delta, "type") == "text_delta") Append(Field(delta, "text"));
                break;
            case "message_delta":
                if (evt.TryGetProperty("delta", out var finish)) FinishReason(Field(finish, "stop_reason"));
                break;
            case "error": failed = true; break;
        }
    }

    void ServerEvent(bool claude, string data)
    {
        if (data == "[DONE]" && !claude) { complete = true; return; }
        using var json = JsonDocument.Parse(data);
        var root = json.RootElement;
        if (root.TryGetProperty("error", out _)) failed = true;
        else if (claude)
        {
            ClaudeEvent(root);
            if (Field(root, "type") == "message_stop") complete = true;
        }
        else if (root.TryGetProperty("choices", out var choices) && choices.GetArrayLength() > 0)
        {
            FinishReason(Field(choices[0], "finish_reason"));
            if (choices[0].TryGetProperty("delta", out var delta)) Append(Field(delta, "content"));
        }
    }

    public async Task ReadEvents(StreamReader reader, bool claude, CancellationToken token)
    {
        var data = new StringBuilder();
        await ReadLines(reader, line => {
            if (line.StartsWith("data:", StringComparison.Ordinal))
            {
                if (data.Length > 0) data.Append('\n');
                data.Append(line.AsSpan(5).TrimStart());
            }
            else if (line.Length == 0 && data.Length > 0)
            {
                ServerEvent(claude, data.ToString());
                data.Clear();
            }
        }, token, () => complete || failed);
        // Some compatible servers end the stream directly after the final
        // event, with no blank line or separate [DONE] sentinel.
        if (!complete && !failed && data.Length > 0) ServerEvent(claude, data.ToString());
        if (!claude && stopped) complete = true;
    }

    // Bound the input before allocating lines, including a stream with no newline.
    public static async Task ReadLines(StreamReader reader, Action<string> receive, CancellationToken token, Func<bool>? finished = null)
    {
        var line = new StringBuilder();
        var buffer = new char[4096];
        int remaining = 16 * 1024 * 1024;
        while (await reader.ReadAsync(buffer, token) is int count && count > 0)
        {
            remaining -= count;
            if (remaining < 0) throw new InvalidDataException();
            int start = 0;
            for (int i = 0; i < count; i++)
            {
                if (buffer[i] != '\n') continue;
                line.Append(buffer, start, i - start);
                receive(line.ToString().TrimEnd('\r'));
                if (finished?.Invoke() == true) return;
                line.Clear();
                start = i + 1;
            }
            line.Append(buffer, start, count - start);
            if (line.Length > 2_097_152) throw new InvalidDataException();
        }
        if (line.Length > 0) receive(line.ToString().TrimEnd('\r'));
    }
}
