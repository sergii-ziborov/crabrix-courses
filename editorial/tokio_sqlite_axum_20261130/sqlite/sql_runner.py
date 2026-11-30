"""Desktop stand-in for the Crabrix on-device SQL host: one bridge call per process.

It is a line-by-line port of ProjectSQLDatabase.execute/json in crabrix-poc
(Crabrix/Features/Compiler/ProjectWorkflowTools.swift) onto Apple's own SQLite
C library through ctypes, so the same C calls make the same decisions:

  * sqlite3_open_v2 + busy timeout 1000 ms, sqlite3_limit LENGTH 256 KiB,
    SQL_LENGTH 64 KiB, COLUMN 128, ATTACHED 0, EXPR_DEPTH 64;
  * PRAGMA foreign_keys=ON; max_page_count=2048; journal_mode=DELETE run before
    the authorizer is installed;
  * the authorizer DENIES ATTACH, DETACH, every PRAGMA and the functions
    load_extension, readfile and writefile;
  * a prepare_v2/tail loop: statements are prepared one at a time after the
    previous one ran; readOnly requests reject any statement for which
    sqlite3_stmt_readonly() is 0; at most 64 statements; bound parameters only
    with exactly one statement; sqlite3_bind_parameter_count must equal the
    number of supplied values;
  * at most 1000 rows and 64 KiB of result text; every non-NULL value is read
    with sqlite3_column_text, NULL becomes JSON null;
  * progress handler every 1000 VM steps, 10000 ticks or 2 s;
  * a failed script rolls back an open transaction; a script that ends inside a
    transaction is rolled back and reported as an error;
  * output {"changes","columns","rows"} with sorted keys, or {"error": message}.

Request: argv[1] = {"sql": ..., "params": [...], "readOnly": bool}
Database file: $ROUTE_SQL_DATABASE (the verifier deletes it before each graded run).
Library: $CRABRIX_SQLITE_LIBRARY or /usr/lib/libsqlite3.dylib.

Documented difference: the device keeps ONE connection (an in-memory database)
for a whole graded run; this runner opens one connection per call. Connection
state therefore does not carry across calls here: sqlite3_changes() starts at 0
and TEMP objects vanish. The private callers never depend on either.
"""
import ctypes
import json
import os
import sys
import time

LIB = ctypes.CDLL(os.environ.get("CRABRIX_SQLITE_LIBRARY", "/usr/lib/libsqlite3.dylib"))
SQLITE_OK, SQLITE_DENY, SQLITE_ROW, SQLITE_DONE, SQLITE_NULL = 0, 1, 100, 101, 5
SQLITE_PRAGMA, SQLITE_ATTACH, SQLITE_DETACH, SQLITE_FUNCTION = 19, 24, 25, 31
OPEN_FLAGS = 0x2 | 0x4 | 0x10000  # READWRITE | CREATE | FULLMUTEX
TRANSIENT = ctypes.c_void_p(-1)
AUTHORIZER = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_int, ctypes.c_char_p,
                              ctypes.c_char_p, ctypes.c_char_p, ctypes.c_char_p)
PROGRESS = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p)

for name, restype, argtypes in [
    ("sqlite3_open_v2", ctypes.c_int, [ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p), ctypes.c_int, ctypes.c_char_p]),
    ("sqlite3_close", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_busy_timeout", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_limit", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]),
    ("sqlite3_exec", ctypes.c_int, [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]),
    ("sqlite3_set_authorizer", ctypes.c_int, [ctypes.c_void_p, AUTHORIZER, ctypes.c_void_p]),
    ("sqlite3_progress_handler", None, [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p]),
    ("sqlite3_prepare_v2", ctypes.c_int, [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int,
                                          ctypes.POINTER(ctypes.c_void_p), ctypes.POINTER(ctypes.c_void_p)]),
    ("sqlite3_finalize", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_stmt_readonly", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_bind_parameter_count", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_bind_null", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_bind_int64", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int, ctypes.c_int64]),
    ("sqlite3_bind_double", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int, ctypes.c_double]),
    ("sqlite3_bind_text", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p]),
    ("sqlite3_column_count", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_column_name", ctypes.c_char_p, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_column_type", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_column_bytes", ctypes.c_int, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_column_text", ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_int]),
    ("sqlite3_step", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_errmsg", ctypes.c_char_p, [ctypes.c_void_p]),
    ("sqlite3_get_autocommit", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_changes", ctypes.c_int, [ctypes.c_void_p]),
    ("sqlite3_libversion", ctypes.c_char_p, []),
]:
    function = getattr(LIB, name)
    function.restype, function.argtypes = restype, argtypes


class Failure(Exception):
    """ProjectWorkflowFailure: its message becomes {"error": message}."""


@AUTHORIZER
def authorize(_context, action, a, b, _database, _trigger):
    if action in (SQLITE_ATTACH, SQLITE_DETACH, SQLITE_PRAGMA):
        return SQLITE_DENY
    if action == SQLITE_FUNCTION:
        raw = b if b is not None else a
        if raw is not None and raw.decode() in ("load_extension", "readfile", "writefile"):
            return SQLITE_DENY
    return SQLITE_OK


def open_database(path: str) -> ctypes.c_void_p:
    handle = ctypes.c_void_p()
    if LIB.sqlite3_open_v2(path.encode(), ctypes.byref(handle), OPEN_FLAGS, None) != SQLITE_OK:
        message = LIB.sqlite3_errmsg(handle).decode() if handle else "Cannot open database."
        if handle:
            LIB.sqlite3_close(handle)
        raise Failure(message)
    LIB.sqlite3_busy_timeout(handle, 1000)
    for limit, value in [(0, 256 * 1024), (1, 64 * 1024), (2, 128), (7, 0), (3, 64)]:
        LIB.sqlite3_limit(handle, limit, value)
    LIB.sqlite3_exec(handle, b"PRAGMA foreign_keys=ON; PRAGMA max_page_count=2048; PRAGMA journal_mode=DELETE;",
                     None, None, None)
    LIB.sqlite3_set_authorizer(handle, authorize, None)
    return handle


def bind(statement, slot: int, value) -> None:
    if value is None:
        code = LIB.sqlite3_bind_null(statement, slot)
    elif isinstance(value, bool) or isinstance(value, int):
        if not -(2 ** 63) <= int(value) < 2 ** 63:
            raise Failure("SQL integer is outside the signed 64-bit range.")
        code = LIB.sqlite3_bind_int64(statement, slot, int(value))
    elif isinstance(value, float):
        code = LIB.sqlite3_bind_double(statement, slot, value)
    elif isinstance(value, str):
        data = value.encode()
        if len(data) > 256 * 1024:
            raise Failure("SQL text value exceeds 256 KiB.")
        code = LIB.sqlite3_bind_text(statement, slot, data, len(data), TRANSIENT)
    else:
        raise Failure("SQL values must be strings, numbers or null.")
    if code != SQLITE_OK:
        raise Failure("Cannot bind SQL value.")


def execute(handle, sql: str, parameters: list, read_only: bool) -> dict:
    if "\0" in sql or len(sql.encode()) > 65536 or len(parameters) > 128:
        raise Failure("SQL exceeds the database command limits.")
    budget = {"ticks": 10000, "deadline": time.monotonic() + 2}

    @PROGRESS
    def progress(_context):
        budget["ticks"] -= 1
        return 1 if budget["ticks"] <= 0 or time.monotonic() > budget["deadline"] else 0

    LIB.sqlite3_progress_handler(handle, 1000, ctypes.cast(progress, ctypes.c_void_p), None)
    columns, rows, total, statements = [], [], 0, 0
    source = ctypes.create_string_buffer(sql.encode())
    try:
        cursor = ctypes.addressof(source)
        while ctypes.c_char.from_address(cursor).value != b"\0":
            statement, tail = ctypes.c_void_p(), ctypes.c_void_p()
            if LIB.sqlite3_prepare_v2(handle, cursor, -1, ctypes.byref(statement), ctypes.byref(tail)) != SQLITE_OK:
                raise Failure(LIB.sqlite3_errmsg(handle).decode())
            if tail.value == cursor:
                break
            cursor = tail.value
            if not statement.value:
                continue
            try:
                if read_only and LIB.sqlite3_stmt_readonly(statement) == 0:
                    raise Failure("The verification query must be read-only.")
                statements += 1
                if statements > 64 or not (not parameters or statements == 1):
                    raise Failure("Use one parameterized statement or at most 64 script statements.")
                if LIB.sqlite3_bind_parameter_count(statement) != len(parameters):
                    raise Failure("The SQL parameter count does not match the supplied values.")
                for index, value in enumerate(parameters):
                    bind(statement, index + 1, value)
                count = LIB.sqlite3_column_count(statement)
                if count > 0:
                    columns, rows = [LIB.sqlite3_column_name(statement, i).decode() for i in range(count)], []
                status = LIB.sqlite3_step(statement)
                while status == SQLITE_ROW:
                    row = []
                    for index in range(count):
                        if LIB.sqlite3_column_type(statement, index) == SQLITE_NULL:
                            row.append(None)
                            continue
                        length = LIB.sqlite3_column_bytes(statement, index)
                        total += length
                        if total > 65536:
                            raise Failure("SQL result exceeds 64 KiB; add LIMIT or select fewer columns.")
                        pointer = LIB.sqlite3_column_text(statement, index)
                        row.append(ctypes.string_at(pointer, length).decode("utf-8", "replace") if pointer else "")
                    rows.append(row)
                    if len(rows) > 1000:
                        raise Failure("SQL result exceeds 1000 rows; add LIMIT.")
                    status = LIB.sqlite3_step(statement)
                if status != SQLITE_DONE:
                    raise Failure(LIB.sqlite3_errmsg(handle).decode())
            finally:
                LIB.sqlite3_finalize(statement)
    except Exception:
        if LIB.sqlite3_get_autocommit(handle) == 0:
            LIB.sqlite3_exec(handle, b"ROLLBACK", None, None, None)
        raise
    finally:
        LIB.sqlite3_progress_handler(handle, 0, None, None)
    if LIB.sqlite3_get_autocommit(handle) == 0:
        LIB.sqlite3_exec(handle, b"ROLLBACK", None, None, None)
        raise Failure("Uncommitted transaction rolled back. Include COMMIT or ROLLBACK in the same command/script.")
    return {"columns": columns, "rows": rows, "changes": LIB.sqlite3_changes(handle)}


def respond(request_text: str, path: str) -> str:
    try:
        request = json.loads(request_text)
        if len(request_text.encode()) > 65536 or not isinstance(request, dict) or not isinstance(request.get("sql"), str):
            raise Failure("Expected {sql, params} JSON.")
        params = request.get("params")
        handle = open_database(path)
        try:
            value = execute(handle, request["sql"], params if isinstance(params, list) else [],
                            request.get("readOnly") is True)
        finally:
            LIB.sqlite3_close(handle)
    except Exception as error:  # the bridge reports every failure as {"error": ...}
        value = {"error": str(error)}
    # JSONSerialization with .sortedKeys: compact, sorted, "/" escaped, UTF-8 kept.
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).replace("/", "\\/")


if __name__ == "__main__":
    if sys.argv[1:] == ["--version"]:
        print(LIB.sqlite3_libversion().decode())
    else:
        print(respond(sys.argv[1], os.environ["ROUTE_SQL_DATABASE"]))
