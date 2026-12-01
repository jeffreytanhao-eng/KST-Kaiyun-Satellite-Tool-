use std::env;

/// 服务运行配置，全部通过环境变量注入。
#[derive(Debug, Clone)]
pub struct Config {
    /// HTTP 监听地址，默认 0.0.0.0:8080。
    pub http_addr: String,
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_ttl_hours: i64,
    pub admin_username: String,
    pub admin_password: String,
    /// AI 服务开关；留空时根据是否配置 API Key 自动判断。
    pub ai_enabled: bool,
    /// 兼容 OpenAI 协议的接口根地址。
    pub ai_base_url: String,
    pub ai_api_key: String,
    pub ai_model: String,
    pub ai_timeout_seconds: u64,
    /// Space-Track 账号（用于导入/更新 TLE；留空则视为未配置）。
    pub space_track_username: String,
    pub space_track_password: String,
    /// 任务结果保留小时数（超期由后台清理）。
    pub job_retention_hours: i64,
    /// 后台清理周期（分钟）。
    pub job_cleanup_interval_minutes: u64,
    /// 结果缓存有效期（小时），仅复用该时间窗口内、参数与场景内容完全一致的成功结果。
    pub job_cache_hours: i64,
    /// 官方闰秒内核（LSK）路径；留空使用内置快照。
    pub lsk_path: Option<String>,
    /// IERS finals2000A 格式 EOP 路径；留空时按 UTC≈UT1 运行。
    pub eop_path: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url =
            env::var("DATABASE_URL").map_err(|_| "缺少环境变量 DATABASE_URL".to_string())?;
        let jwt_secret =
            env::var("KST_JWT_SECRET").map_err(|_| "缺少环境变量 KST_JWT_SECRET".to_string())?;
        if jwt_secret.len() < 32 {
            return Err("KST_JWT_SECRET 长度至少 32 个字符".to_string());
        }

        let jwt_ttl_hours = env::var("KST_JWT_TTL_HOURS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(12);

        let ai_api_key = env::var("KST_AI_API_KEY").unwrap_or_default();
        let ai_model = env::var("KST_AI_MODEL").unwrap_or_default();
        let ai_enabled = env::var("KST_AI_ENABLED")
            .ok()
            .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(!ai_api_key.trim().is_empty() && !ai_model.trim().is_empty());

        Ok(Self {
            http_addr: env::var("KST_HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
            database_url,
            jwt_secret,
            jwt_ttl_hours,
            admin_username: env::var("KST_ADMIN_USERNAME").unwrap_or_else(|_| "admin".to_string()),
            admin_password: env::var("KST_ADMIN_PASSWORD").unwrap_or_default(),
            ai_enabled,
            ai_base_url: env::var("KST_AI_BASE_URL")
                .unwrap_or_else(|_| "https://ark.cn-beijing.volces.com/api/v3".to_string()),
            ai_api_key,
            ai_model,
            ai_timeout_seconds: env::var("KST_AI_TIMEOUT_SECONDS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(60),
            space_track_username: env::var("KST_SPACETRACK_USERNAME").unwrap_or_default(),
            space_track_password: env::var("KST_SPACETRACK_PASSWORD").unwrap_or_default(),
            job_retention_hours: env::var("KST_JOB_RETENTION_HOURS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(168),
            job_cleanup_interval_minutes: env::var("KST_JOB_CLEANUP_INTERVAL_MINUTES")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(60),
            job_cache_hours: env::var("KST_JOB_CACHE_HOURS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(24),
            lsk_path: env::var("KST_LSK_PATH").ok().filter(|value| !value.trim().is_empty()),
            eop_path: env::var("KST_EOP_PATH").ok().filter(|value| !value.trim().is_empty()),
        })
    }
}
