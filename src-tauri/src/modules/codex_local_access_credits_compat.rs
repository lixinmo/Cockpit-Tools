//! Preserve local Credits settings when retired engine configurations move to Native.
//! No engine-selection or Go budget policy lives here: upstream dispatch is Native-only.
use crate::models::codex_local_access::{
    CodexLocalAccessCollection, CodexLocalAccessCreditsPolicy, CodexLocalAccessGatewayMode,
};

pub(crate) fn has_restrictions(collection: &CodexLocalAccessCollection) -> bool {
    collection.credits_policy != CodexLocalAccessCreditsPolicy::Default
        || collection.account_credits_allowed.values().any(|allowed| !allowed)
}

pub(crate) fn needs_migration(collection: &CodexLocalAccessCollection) -> bool {
    !collection.native_gateway_default_migrated
        || !collection.native_credits_policy_migrated
        || collection.gateway_mode != CodexLocalAccessGatewayMode::Native
}
