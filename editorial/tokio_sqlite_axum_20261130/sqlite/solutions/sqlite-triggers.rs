/// One SQL script of CREATE TRIGGER statements for notes and note_history (see the
/// lesson task). An edit of title or body bumps version and updated_at and keeps the
/// old text in note_history; a delete keeps the last text; nothing else is recorded.
pub fn triggers_sql() -> &'static str {
    "\
CREATE TRIGGER notes_edit AFTER UPDATE OF title, body ON notes
WHEN OLD.title IS NOT NEW.title OR OLD.body IS NOT NEW.body
BEGIN
    INSERT INTO note_history (note_id, action, old_title, old_body, version)
        VALUES (OLD.id, 'update', OLD.title, OLD.body, OLD.version);
    UPDATE notes
        SET version = OLD.version + 1,
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE id = OLD.id;
END;
CREATE TRIGGER notes_delete AFTER DELETE ON notes
BEGIN
    INSERT INTO note_history (note_id, action, old_title, old_body, version)
        VALUES (OLD.id, 'delete', OLD.title, OLD.body, OLD.version);
END;
"
}
