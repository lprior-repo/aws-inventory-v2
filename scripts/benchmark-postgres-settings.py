#!/usr/bin/env python3
"""Read benchmark settings without placing a database URL in process arguments."""

import ctypes
import ctypes.util
import os
import sys

url = os.environ.get("INVENTORY_POSTGRES_URL")
if not url:
    raise SystemExit("INVENTORY_POSTGRES_URL is required")
library = ctypes.util.find_library("pq")
if not library:
    raise SystemExit("libpq is required to inspect PostgreSQL settings")
pq = ctypes.CDLL(library)
pq.PQconnectdb.argtypes = [ctypes.c_char_p]
pq.PQconnectdb.restype = ctypes.c_void_p
pq.PQstatus.argtypes = [ctypes.c_void_p]
pq.PQstatus.restype = ctypes.c_int
pq.PQexec.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
pq.PQexec.restype = ctypes.c_void_p
pq.PQresultStatus.argtypes = [ctypes.c_void_p]
pq.PQresultStatus.restype = ctypes.c_int
pq.PQntuples.argtypes = [ctypes.c_void_p]
pq.PQntuples.restype = ctypes.c_int
pq.PQgetvalue.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
pq.PQgetvalue.restype = ctypes.c_char_p
pq.PQclear.argtypes = [ctypes.c_void_p]
pq.PQfinish.argtypes = [ctypes.c_void_p]

connection = pq.PQconnectdb(url.encode())
if not connection:
    raise SystemExit("Could not allocate a PostgreSQL connection")
try:
    if pq.PQstatus(connection) != 0:
        raise RuntimeError("Could not connect to PostgreSQL")
    result = pq.PQexec(
        connection,
        b"SELECT name,setting,unit FROM pg_settings WHERE name IN "
        b"('server_version','data_directory','fsync','synchronous_commit',"
        b"'full_page_writes','wal_level','max_wal_size') ORDER BY name",
    )
    if not result:
        raise RuntimeError("PostgreSQL settings query failed")
    try:
        if pq.PQresultStatus(result) != 2:  # PGRES_TUPLES_OK
            raise RuntimeError("PostgreSQL settings query failed")
        print("name\tsetting\tunit")
        for row in range(pq.PQntuples(result)):
            values = [pq.PQgetvalue(result, row, col).decode("utf-8") for col in range(3)]
            if any("\t" in value or "\n" in value or "\r" in value for value in values):
                raise RuntimeError("PostgreSQL setting cannot be represented as TSV")
            print("\t".join(values))
    finally:
        pq.PQclear(result)
except RuntimeError as error:
    print(error, file=sys.stderr)
    raise SystemExit(1) from error
finally:
    pq.PQfinish(connection)
