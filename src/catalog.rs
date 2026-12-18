use crate::studio::{Cmd, Ctx, Document, Status, Studio};
use sql_studio::db::Request;
use sql_studio::preferences::Translate;
use warpui::clipboard::ClipboardContent;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Destination {
    #[default]
    Editor,
    Clipboard,
    File,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Report {
    Details,
    Activity,
    Diagrams,
    Relations,
    External,
    ExternalTables,
    Types,
    Store,
    Slow,
    Events,
    Profiler,
    RecentEvents,
    Files,
    Partitions,
    Users,
    Roles,
    Schemas,
    Permissions,
}

// Reports are bounded, read-only snapshots. Nothing in the extended catalog
// runs on login. A restricted DMV can fail independently of the object tree.
impl Report {
    pub fn label(self, t: Translate) -> &'static str {
        use Report::*;
        match self {
            Details => t("Object Explorer Details", "Detalles de objetos"),
            Activity => t("Activity Monitor", "Monitor de actividad"),
            Diagrams => t("Saved diagrams", "Diagramas guardados"),
            Relations => t("Foreign keys", "Claves externas"),
            External => t("External data sources", "Orígenes de datos externos"),
            ExternalTables => t("External tables", "Tablas externas"),
            Types => t("User-defined types", "Tipos definidos por el usuario"),
            Store => t("Query Store options", "Opciones de Query Store"),
            Slow => t("Top queries by duration", "Consultas más lentas"),
            Events => t("Event sessions", "Sesiones de eventos"),
            RecentEvents => t("Recent ring buffer events", "Eventos recientes en memoria"),
            Profiler => t("Live session targets", "Destinos de sesiones activas"),
            Files => t("Database files", "Archivos de datos"),
            Partitions => t("Partition schemes", "Esquemas de partición"),
            Users => t("Users", "Usuarios"),
            Roles => t("Roles", "Roles"),
            Schemas => t("Schemas", "Esquemas"),
            Permissions => t("Permissions", "Permisos"),
        }
    }

    fn sql(self, azure: bool) -> &'static str {
        use Report::*;
        match self {
            Details => {
                "SELECT TOP (1000) SCHEMA_NAME(schema_id) AS [schema], name, type_desc, create_date, modify_date\nFROM sys.objects WHERE is_ms_shipped=0 ORDER BY 1,2;"
            }
            Activity => {
                "SELECT TOP (1000) session_id, DB_NAME(database_id) AS [database], status, command, blocking_session_id, wait_type, wait_time, cpu_time, total_elapsed_time, reads, writes\nFROM sys.dm_exec_requests WHERE session_id <> @@SPID ORDER BY total_elapsed_time DESC;"
            }
            Diagrams => {
                "IF OBJECT_ID(N'dbo.sysdiagrams', N'U') IS NOT NULL\n    SELECT TOP (1000) diagram_id, name, principal_id, version FROM dbo.sysdiagrams ORDER BY name;\nELSE SELECT N'No visible diagrams' AS [Database Diagrams];"
            }
            Relations => {
                "SELECT TOP (1000) OBJECT_SCHEMA_NAME(parent_object_id) AS [schema], OBJECT_NAME(parent_object_id) AS [table], name, OBJECT_NAME(referenced_object_id) AS referenced_table\nFROM sys.foreign_keys ORDER BY 1,2,3;"
            }
            External => {
                "SELECT TOP (1000) name, type_desc, location FROM sys.external_data_sources ORDER BY name;"
            }
            ExternalTables => {
                "SELECT TOP (1000) SCHEMA_NAME(schema_id) AS [schema], name, location FROM sys.external_tables ORDER BY 1,2;"
            }
            Types => {
                "SELECT TOP (1000) SCHEMA_NAME(schema_id) AS [schema], name, max_length, is_table_type FROM sys.types WHERE is_user_defined=1 ORDER BY 1,2;"
            }
            Store => "SELECT * FROM sys.database_query_store_options;",
            Slow => {
                "SELECT TOP (50) q.query_id, s.last_execution_time, s.count_executions, s.avg_duration / 1000.0 AS average_ms, t.query_sql_text\nFROM sys.query_store_runtime_stats s JOIN sys.query_store_plan p ON s.plan_id=p.plan_id\nJOIN sys.query_store_query q ON p.query_id=q.query_id JOIN sys.query_store_query_text t ON q.query_text_id=t.query_text_id\nORDER BY s.avg_duration DESC;"
            }
            Events if azure => "SELECT TOP (1000) * FROM sys.database_event_sessions;",
            Events => "SELECT TOP (1000) * FROM sys.server_event_sessions;",
            RecentEvents if azure => {
                "SELECT TOP (100) s.name,ev.value('(@timestamp)[1]','datetime2') AS utc_time, ev.value('(@name)[1]','nvarchar(256)') AS event_name, ev.query('.') AS details\nFROM sys.dm_xe_database_sessions s JOIN sys.dm_xe_database_session_targets t ON t.event_session_address=s.address\nCROSS APPLY (SELECT TRY_CAST(t.target_data AS xml)) b(data) CROSS APPLY b.data.nodes('/RingBufferTarget/event') x(ev)\nWHERE t.target_name='ring_buffer' ORDER BY utc_time DESC;"
            }
            RecentEvents => {
                "SELECT TOP (100) s.name,ev.value('(@timestamp)[1]','datetime2') AS utc_time, ev.value('(@name)[1]','nvarchar(256)') AS event_name, ev.query('.') AS details\nFROM sys.dm_xe_sessions s JOIN sys.dm_xe_session_targets t ON t.event_session_address=s.address\nCROSS APPLY (SELECT TRY_CAST(t.target_data AS xml)) b(data) CROSS APPLY b.data.nodes('/RingBufferTarget/event') x(ev)\nWHERE t.target_name='ring_buffer' ORDER BY utc_time DESC;"
            }
            Profiler if azure => {
                "SELECT TOP (100) s.name,t.target_name,t.execution_count,t.target_data\nFROM sys.dm_xe_database_sessions s JOIN sys.dm_xe_database_session_targets t ON t.event_session_address=s.address;"
            }
            Profiler => {
                "SELECT TOP (100) s.name,t.target_name,t.execution_count,t.target_data\nFROM sys.dm_xe_sessions s JOIN sys.dm_xe_session_targets t ON t.event_session_address=s.address;"
            }
            Files => {
                "SELECT TOP (1000) name,type_desc,state_desc,size/128.0 AS size_mb FROM sys.database_files;"
            }
            Partitions => {
                "SELECT TOP (1000) name, data_space_id, function_id FROM sys.partition_schemes ORDER BY name;"
            }
            Users => {
                "SELECT TOP (1000) name,type_desc,default_schema_name FROM sys.database_principals WHERE type IN ('S','U','G','E','X') ORDER BY name;"
            }
            Roles => {
                "SELECT TOP (1000) name,is_fixed_role FROM sys.database_principals WHERE type='R' ORDER BY name;"
            }
            Schemas => {
                "SELECT TOP (1000) name,USER_NAME(principal_id) AS owner_name FROM sys.schemas ORDER BY name;"
            }
            Permissions => {
                "SELECT TOP (1000) USER_NAME(grantee_principal_id) AS grantee,class_desc,state_desc,permission_name FROM sys.database_permissions ORDER BY 1,2;"
            }
        }
    }
}

impl Studio {
    pub fn report(&mut self, report: Report, ctx: &mut Ctx<'_>) {
        let sql = if self.conn().demo() {
            "SELECT type, name, sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY 1,2;"
        } else {
            report.sql(self.conn().azure)
        };
        self.read_tab(report.label(self.t()).into(), sql, ctx);
    }
    fn read_tab(&mut self, name: String, sql: &str, ctx: &mut Ctx<'_>) {
        if self.conn().busy || self.conn().driver.is_none() {
            return;
        }
        self.conn_mut().add_tab(Document::new(name, sql));
        self.grid_focus = false;
        self.show_output = true;
        self.request(
            Request::Query {
                batches: vec![sql.into()],
            },
            ctx,
        );
    }
    pub fn inspect(&mut self, i: usize, ctx: &mut Ctx<'_>) {
        let Some(object) = self.conn().objects.get(i) else {
            return;
        };
        let title = object.name.clone();
        let name = object.qualified(false).replace('\'', "''");
        let sql = if self.conn().demo() {
            format!(
                "SELECT * FROM pragma_table_xinfo('{}');",
                object.name.replace('\'', "''")
            )
        } else if matches!(object.kind.as_str(), "view" | "table") {
            format!(
                "DECLARE @id int = OBJECT_ID(N'{name}');\nSELECT column_id,name,TYPE_NAME(user_type_id) AS data_type,max_length,precision,scale,is_nullable,is_identity,is_computed\nFROM sys.columns WHERE object_id=@id ORDER BY column_id;\nSELECT name,type_desc,is_unique,is_primary_key FROM sys.indexes WHERE object_id=@id;\nSELECT name,type_desc FROM sys.objects WHERE parent_object_id=@id;"
            )
        } else {
            format!(
                "SELECT name,type_desc,create_date,modify_date,OBJECT_DEFINITION(object_id) AS definition\nFROM sys.objects WHERE object_id=OBJECT_ID(N'{name}');"
            )
        };
        self.read_tab(title, &sql, ctx);
    }
    pub fn get_script(&mut self, dest: Destination, ctx: &mut Ctx<'_>) {
        let Some(obj) = self.desk.object.as_ref() else {
            return;
        };
        if self.conn().busy || !self.conn().objects.contains(obj) {
            return;
        }
        self.desk.destination = dest;
        self.request(
            Request::Script {
                schema: obj.schema.clone(),
                name: obj.name.clone(),
                action: self.desk.action.to_string(),
            },
            ctx,
        );
    }
    pub fn script_ready(
        &mut self,
        i: usize,
        name: String,
        text: String,
        dest: Destination,
        ctx: &mut Ctx<'_>,
    ) {
        if text.len() > 4 * 1024 * 1024 {
            self.error(self.t()("Script exceeds 4 MiB.", "El script supera 4 MiB."));
            return;
        }
        if dest == Destination::Clipboard {
            ctx.clipboard().write(ClipboardContent::plain_text(text));
            self.connections[i].doc_mut().status = Status::Copied;
        } else {
            self.connections[i].add_tab(Document::new(name, &text));
            if i == self.current {
                self.grid_focus = false;
                if dest == Destination::File {
                    self.files(Cmd::Save, ctx);
                }
            }
        }
    }
}
