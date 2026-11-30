/// The SQL that upgrades a database at `current_version` to version 2, or `None`
/// when this step does not apply. See the lesson task for the v2 schema.
pub fn migration_for(current_version: i64) -> Option<&'static str> {
    todo!("implement the contract")
}
