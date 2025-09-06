use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub fn init_log() {
    let subscriber = tracing_subscriber::Registry::default()
        .with(fmt::layer())
        .with(EnvFilter::from_default_env());
    let _ = subscriber.try_init();
}
