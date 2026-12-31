//! Capability discovery: `rpc_describe`, which every resolved caller may call.
//!
//! `meta` holds this one command; every resolved caller holds `meta:read`.

chimera_rpc::namespace!(expose = [http, local]);

use crate::registry::RpcDescribeContext;
use chimera_rpc_protocol::RpcDescribeResponse;

#[chimera_rpc::rpc(query, operation = chimera_rpc_protocol::operations::RpcDescribe, expose = [http, local])]
#[specta::specta]
pub fn rpc_describe(context: RpcDescribeContext) -> RpcDescribeResponse {
    context.into_response()
}

use crate::registry::RpcState;
use chimera_core::client::ChimeraClient;
/// Whether this host requires desktop first-run setup before mounting its GUI.
/// The separate server has no such gate; this reveals no acceptance metadata.
#[chimera_rpc::rpc(query)]
#[specta::specta]
pub fn get_usage_notice_required(client: RpcState<'_, ChimeraClient>) -> bool {
    client.usage_notice_required_for_gui()
}
