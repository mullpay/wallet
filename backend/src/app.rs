use crate::*;

#[derive(Clone)]
pub struct AppState {
	pub env: env::Env,
	pub pool: sqlx::sqlite::SqlitePool,
	pub eulen_client: eulen::Client,
}

impl AppState {
	pub async fn init() -> error::Result<Self> {
		let env = env::Env::init()?;
		let pool = db::connect(&env.database_url).await?;
		let eulen_client = eulen::Client::init(&env).await?;

		Ok(Self { pool, env, eulen_client })
	}
}
