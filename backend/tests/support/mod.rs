//! Integration tests each get an independent PostgreSQL schema.
//! The application schema and its reader accounts are never modified.
use sqlx::{postgres::PgPoolOptions, PgPool};

pub struct Database {
    pub pool: PgPool,
    pub schema: String,
    admin: PgPool,
}

impl Database {
    pub async fn new() -> Self {
        let database = Self::empty().await;
        crate::migrations::migrator()
            .run(&database.pool)
            .await
            .unwrap();
        database
    }

    pub async fn empty() -> Self {
        let url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL required for real PostgreSQL integration tests");
        let admin = PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .unwrap();
        // Only a constant prefix and a locally generated integer enter identifier SQL.
        let schema = format!("test_{:016x}", getrandom::u64().unwrap());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await
            .unwrap();
        let search = format!("SET search_path TO {schema}");
        let pool = PgPoolOptions::new()
            .max_connections(6)
            .after_connect(move |conn, _| {
                let search = search.clone();
                Box::pin(async move {
                    sqlx::query(sqlx::AssertSqlSafe(search))
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
            .unwrap();
        Self {
            pool,
            schema,
            admin,
        }
    }

    pub async fn close(self) {
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA {} CASCADE",
            self.schema
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }
}
