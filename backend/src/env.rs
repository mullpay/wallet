use crate::*;

use std::env;

#[derive(Debug, Clone)]
pub struct Env {
	pub database_url: String,
	pub server_addr: String,
	pub server_port: u16,
	pub eulen_client_id: String,
	pub eulen_client_secret: String,
	pub eulen_webhook_secret: String,
	pub spark_address: String,
	pub jwt_secret: String,
	pub jwt_expiration_seconds: u64,
	pub jwt_challenge_secret: String,
	pub jwt_challenge_expiration_seconds: u64,
}

impl Env {
	pub fn init() -> error::Result<Self> {
		let _ = dotenvy::dotenv();

		let server_addr = get_env("SERVER_ADDR")?;
		let server_port = get_env("SERVER_PORT")?.parse()?;
		let database_url = get_env("DATABASE_URL")?;

		let eulen_client_id = get_env("EULEN_CLIENT_ID")?;
		let eulen_client_secret = get_env("EULEN_CLIENT_SECRET")?;
		let eulen_webhook_secret = get_env("EULEN_WEBHOOK_SECRET")?;

		let spark_address = get_env("SPARK_ADDRESS")?;

		let jwt_secret = get_env("JWT_SECRET")?;
		let jwt_expiration_seconds = get_env("JWT_EXPIRATION_SECONDS")?.parse()?;
		let jwt_challenge_secret = get_env("JWT_CHALLENGE_SECRET")?;
		let jwt_challenge_expiration_seconds = get_env("JWT_CHALLENGE_EXPIRATION_SECONDS")?.parse()?;

		Ok(Self {
			database_url,
			server_addr,
			server_port,
			eulen_client_id,
			eulen_client_secret,
			eulen_webhook_secret,
			spark_address,
			jwt_secret,
			jwt_expiration_seconds,
			jwt_challenge_secret,
			jwt_challenge_expiration_seconds,
		})
	}
}

fn get_env(key: &'static str) -> error::Result<String> {
	Ok(env::var(key).map_err(|err| error::Error::Var(err, key))?)
}
