use crate::*;

use std::sync;

const API_URL: &str = "https://depix.eulen.app/api";
const TOKEN_REFRESH_MARGIN: u64 = 16;

#[derive(Clone)]
struct Session {
	token: String,
	refresh_token: String,
	expires_at: u64,
	refresh_expires_at: u64,
}

#[derive(Clone)]
pub struct Client {
	http_client: reqwest::Client,
	client_id: String,
	client_secret: String,
	session: std::sync::Arc<tokio::sync::RwLock<Option<Session>>>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DepixResponse<T: serde::Serialize, E: serde::Serialize = ErrorResponse> {
	response: DepixResult<T, E>,
	r#async: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", untagged)]
enum DepixResult<T: serde::Serialize, E: serde::Serialize> {
	Ok(T),
	Err(E),
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePixResponse {
	pub id: uuid::Uuid,
	pub qr_copy_paste: String,
	pub qr_image_url: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorResponse {
	pub error_message: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetDepositStatusResponse {
	pub status: DepositStatus,
	pub value_in_cents: u32,
	#[serde(with = "time::serde::rfc3339")]
	pub expiration: time::OffsetDateTime,
	#[serde(rename = "payerEUID")]
	pub payer_euid: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetUserInfoResponse {
	pub daily_volume_in_cents: u32,
	pub max_daily_in_cents: u32,
	pub daily_limit_reset_time: String,
	pub is_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DepositStatus {
	Pending,
	UnderReview,
	Approved,
	DepixSent,
	Delayed,
	Refunded,
	Canceled,
	Expired,
	Error,
	Unknown,
	WillRefund,
}

pub struct SplitFee {
	pub percent: Decimal,
	pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LoginResponse {
	pub access_token: String,
	pub token_type: String,
	pub expires_in: u64,
	pub refresh_token: String,
	pub refresh_expires_in: u64,
	pub scope: Vec<String>,
}

impl Session {
	pub fn is_token_expired(&self) -> bool {
		let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
		now + TOKEN_REFRESH_MARGIN > self.expires_at
	}
	pub fn is_refresh_token_expired(&self) -> bool {
		let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;
		now > self.refresh_expires_at
	}
}

impl Client {
	pub async fn init(env: &env::Env) -> error::Result<Self> {
		let http_client = reqwest::Client::new();
		let client_id = env.eulen_client_id.clone();
		let client_secret = env.eulen_client_secret.clone();
		let session = sync::Arc::new(tokio::sync::RwLock::new(None));

		Ok(Self {
			http_client,
			client_id,
			client_secret,
			session,
		})
	}

	pub async fn get_access_token(&self) -> error::Result<String> {
		let session = self.session.read().await;

		let login = match session.as_ref() {
			Some(s) if !s.is_token_expired() => return Ok(s.token.clone()),
			Some(s) if !s.is_refresh_token_expired() => self.refresh_token(&s.refresh_token).await?,
			_ => self.login().await?,
		};

		drop(session);

		let access_token = login.access_token.clone();
		let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64;

		let mut session = self.session.write().await;

		*session = Some(Session {
			token: login.access_token,
			refresh_token: login.refresh_token,
			expires_at: login.expires_in + now,
			refresh_expires_at: login.refresh_expires_in + now,
		});

		Ok(access_token)
	}

	pub async fn login(&self) -> error::Result<LoginResponse> {
		Ok(self
			.http_client
			.post(format!("{API_URL}/v2/auth/login"))
			.json(&serde_json::json!({
				"client_id": &self.client_id,
				"client_secret": &self.client_secret
			}))
			.send()
			.await?
			.json::<LoginResponse>()
			.await?)
	}

	pub async fn refresh_token(&self, refresh_token: &str) -> error::Result<LoginResponse> {
		Ok(self
			.http_client
			.post(format!("{API_URL}/v2/auth/refresh"))
			.json(&serde_json::json!({
				"refresh_token": &refresh_token,
			}))
			.send()
			.await?
			.json::<LoginResponse>()
			.await?)
	}

	pub async fn deposit_pix(&self, amount_in_cents: u32, depix_address: Option<&str>, euid: Option<&str>, split: Option<SplitFee>) -> error::Result<CreatePixResponse> {
		let token = self.get_access_token().await?;

		let json = match split {
			Some(split) => serde_json::json!({
				"depixAddress": depix_address,
				"amountInCents": amount_in_cents,
				"euid": euid,
				"splitFee": format!("{}%", split.percent),
				"depixSplitAddress": split.address
			}),
			None => serde_json::json!({
				"depixAddress": depix_address,
				"amountInCents": amount_in_cents,
				"euid": euid
			}),
		};

		Ok(self
			.http_client
			.post(format!("{API_URL}/deposit"))
			.bearer_auth(&token)
			.json(&json)
			.send()
			.await?
			.json::<DepixResponse<CreatePixResponse>>()
			.await?
			.to_result()?)
	}

	pub async fn get_deposit_status(&self, pix_id: uuid::Uuid) -> error::Result<GetDepositStatusResponse> {
		let token = self.get_access_token().await?;

		Ok(self
			.http_client
			.get(format!("{API_URL}/deposit-status?id={pix_id}"))
			.bearer_auth(&token)
			.send()
			.await?
			.json::<DepixResponse<_>>()
			.await?
			.to_result()?)
	}

	pub async fn get_user_info(&self, euid: &str) -> error::Result<GetUserInfoResponse> {
		let token = self.get_access_token().await?;

		Ok(self
			.http_client
			.get(format!("{API_URL}/user-info?euid={euid}"))
			.bearer_auth(&token)
			.send()
			.await?
			.json::<DepixResponse<_>>()
			.await?
			.to_result()?)
	}
}

impl<T: serde::Serialize, E: serde::Serialize> DepixResponse<T, E> {
	#[inline(always)]
	pub fn to_result(self) -> Result<T, E> {
		match self.response {
			DepixResult::Ok(t) => Result::Ok(t),
			DepixResult::Err(e) => Result::Err(e),
		}
	}
}
