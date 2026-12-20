pub mod activity;
pub mod aiedit;
pub mod analysis;
pub mod chart;
pub mod compare;
pub mod completion;
pub mod db;
pub mod edit;
pub mod editor;
pub mod fonts;
pub mod fuzzy;
pub mod grid;
pub mod history;
pub mod params;
pub mod plan;
pub mod preferences;
pub mod profiles;
pub mod snippets;

/// The Windows credential store misreports entries now and then when several
/// threads use it at once: a test may read back nothing right after writing.
/// Tests that touch the native store take this lock and run one at a time.
#[cfg(test)]
pub(crate) fn native_store() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
