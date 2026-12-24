#!/bin/sh
set -eu
# Pass the application secret through the environment instead of process arguments.
# This script only runs on the first initialization of the private database volume.
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<'SQL'
\getenv app_password APP_DB_PASSWORD
CREATE ROLE tellurium WITH LOGIN PASSWORD :'app_password' NOSUPERUSER NOCREATEDB NOCREATEROLE;
GRANT CONNECT, CREATE ON DATABASE tellurium TO tellurium;
GRANT USAGE, CREATE ON SCHEMA public TO tellurium;
SQL
