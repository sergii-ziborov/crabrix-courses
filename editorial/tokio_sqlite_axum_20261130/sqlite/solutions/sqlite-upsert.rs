/// One statement that saves a setting. Parameters: ?1 key, ?2 value, ?3 timestamp
/// (ISO-8601 UTC text). Insert new keys; update existing keys in place, but only
/// when ?3 is newer than the stored updated_at.
pub fn save_setting_sql() -> &'static str {
    "INSERT INTO settings (key, value, created_at, updated_at) VALUES (?1, ?2, ?3, ?3) \
     ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, \
     revision = revision + 1 WHERE excluded.updated_at > settings.updated_at"
}
