//! Shared declarations from the pinned ref proxy.rules.
use crate::{error::Result, registry::RpcState};
use chimera_core::client::ChimeraClient;

#[chimera_rpc::rpc(expose = [http], query)]
#[specta::specta]
pub async fn clash_api_get_providers_rules(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::api::ProvidersRulesRes> {
    Ok(client.clash_rule_providers().await?)
}

#[chimera_rpc::rpc(query, sensitive)]
#[specta::specta]
pub async fn clash_api_get_rule_provider_content(
    client: RpcState<'_, ChimeraClient>,
    query: chimera_core::clash::api::RuleProviderContentQuery,
) -> Result<chimera_core::clash::api::RuleProviderContentPage> {
    Ok(client.clash_rule_provider_content(query).await?)
}

#[chimera_rpc::rpc(expose = [http], query)]
#[specta::specta]
pub async fn clash_api_get_rules(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::api::RulesRes> {
    Ok(client.clash_rules().await?)
}

#[cfg(test)]
mod tests {
    use crate::permission::Authority;
    use chimera_config::application::{Access, Permission, Permissions, Resource};
    use chimera_rpc_protocol::{CommandEffect, RpcTarget, permission::RESOURCES};

    #[test]
    fn rule_provider_content_resource_enforces_proxy_read_sensitivity_and_targets() {
        let resource = RESOURCES
            .iter()
            .find(|item| item.name == "clash_api_get_rule_provider_content")
            .expect("clash_api_get_rule_provider_content resource metadata");
        assert_eq!(resource.namespace, "proxy.rules");
        assert_eq!(resource.effect, CommandEffect::Query);
        assert_eq!(
            resource.permission,
            Permission::new(Resource::Proxy, Access::Read)
        );
        assert!(resource.sensitive);
        assert_eq!(
            resource.targets,
            &[RpcTarget::Desktop, RpcTarget::Http, RpcTarget::Local]
        );
        let authority = Authority::new(&[]);
        let proxy_read = Permissions::NONE.with(Resource::Proxy, Access::Read);
        for &target in resource.targets {
            assert_eq!(
                authority.admit(resource, target, None).unwrap_err().kind,
                "unauthorized"
            );
            assert_eq!(
                authority
                    .admit(resource, target, Some(&Permissions::NONE))
                    .unwrap_err()
                    .kind,
                "forbidden"
            );
            assert!(!authority.visible(resource, target, &Permissions::NONE));
            assert!(authority.visible(resource, target, &proxy_read));
            authority
                .admit(resource, target, Some(&proxy_read))
                .unwrap();
        }
    }
}
