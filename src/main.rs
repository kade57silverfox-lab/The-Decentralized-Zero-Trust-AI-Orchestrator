use tokio_stream::StreamExt;
use tonic::transport::{Certificate, Identity, Server, ServerTlsConfig};
use tonic_web::GrpcWebLayer;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

pub mod proto {
    tonic::include_proto!("orchestrator");
}

// -----------------------------------------------------------------------------
// 📋 Worker Node Registry
// -----------------------------------------------------------------------------
#[derive(Debug, Default)]
struct WorkerRegistry {
    workers: HashMap<String, String>,
    next_index: usize,
}

impl WorkerRegistry {
    fn register(&mut self, node_id: String, address: String) {
        println!("📋 [Registry] Worker registered: {} at {}", node_id, address);
        self.workers.insert(node_id, address);
    }

    fn next_worker(&mut self) -> Option<String> {
        if self.workers.is_empty() {
            return None;
        }
        let addresses: Vec<String> = self.workers.values().cloned().collect();
        let addr = addresses[self.next_index % addresses.len()].clone();
        self.next_index += 1;
        Some(addr)
    }

    fn worker_count(&self) -> usize {
        self.workers.len()
    }

    #[allow(dead_code)]
    fn all_workers(&self) -> Vec<(String, String)> {
        self.workers
            .iter()
            .map(|(id, addr)| (id.clone(), addr.clone()))
            .collect()
    }
}

// -----------------------------------------------------------------------------
// 🧠 Orchestrator Core
// -----------------------------------------------------------------------------
#[derive(Debug)]
pub struct MyOrchestrator {
    registry: Arc<Mutex<WorkerRegistry>>,
}

impl MyOrchestrator {
    pub fn new() -> Self {
        Self {
            registry: Arc::new(Mutex::new(WorkerRegistry::default())),
        }
    }
}

#[tonic::async_trait]
impl proto::orchestrator_service_server::OrchestratorService for MyOrchestrator {

    // -------------------------------------------------------------------------
    // 🛠️ RPC Endpoint 1: Node Handshake & Identity Verification
    // -------------------------------------------------------------------------
    async fn register_node(
        &self,
        request: tonic::Request<proto::NodeIdentity>,
    ) -> std::result::Result<tonic::Response<proto::RegistrationResponse>, tonic::Status> {
        let identity = request.into_inner();
        println!("🖥️ [Handshake] Registration from: {}", identity.node_id);

        let cluster_id = if !identity.node_address.is_empty() {
            let mut reg = self.registry.lock().await;
            reg.register(identity.node_id.clone(), identity.node_address.clone());
            let count = reg.worker_count();
            format!("cluster-alpha-worker-{}", count)
        } else {
            "cluster-alpha-client".to_string()
        };

        let mut reply = proto::RegistrationResponse::default();
        reply.access_granted = true;
        reply.session_token = "secure-token-xyz-generated-2026".to_string();
        reply.assigned_cluster_routing_id = cluster_id;

        Ok(tonic::Response::new(reply))
    }

    // -------------------------------------------------------------------------
    // 📊 RPC Endpoint 2: Telemetry Ingestion Streaming
    // -------------------------------------------------------------------------
    async fn stream_telemetry(
        &self,
        request: tonic::Request<tonic::Streaming<proto::TelemetryPackage>>,
    ) -> std::result::Result<tonic::Response<proto::TelemetryAcknowledgement>, tonic::Status> {
        let mut stream = request.into_inner();

        while let Some(package_result) = stream.next().await {
            match package_result {
                Ok(pkg) => {
                    println!(
                        "📊 [Stream] Telemetry from {}: CPU={:.1}% MEM={:.0}MB STATUS={}",
                        pkg.node_id, pkg.cpu_utilization, pkg.memory_usage_mb, pkg.health_status
                    );
                }
                Err(e) => {
                    return Err(tonic::Status::internal(format!("Stream error: {}", e)));
                }
            }
        }

        let mut reply = proto::TelemetryAcknowledgement::default();
        reply.delivery_success = true;
        Ok(tonic::Response::new(reply))
    }

    // -------------------------------------------------------------------------
    // ⚙️ RPC Endpoint 3: Task Dispatcher — routes to registered worker node
    // -------------------------------------------------------------------------
    async fn dispatch_task(
        &self,
        request: tonic::Request<proto::TaskPayload>,
    ) -> std::result::Result<tonic::Response<proto::TaskResult>, tonic::Status> {
        let payload = request.into_inner();
        println!(
            "⚙️ [Dispatch] Task: {} (model: {})",
            payload.task_id, payload.required_model_type
        );

        let worker_addr = {
            let mut reg = self.registry.lock().await;
            reg.next_worker()
        };

        match worker_addr {
            Some(addr) => {
                println!("🔀 [Router] Forwarding {} → {}", payload.task_id, addr);

                let endpoint =
                    tonic::transport::Endpoint::from_shared(format!("http://{}", addr))
                        .map_err(|e| {
                            tonic::Status::internal(format!("Invalid worker address: {}", e))
                        })?;

                let channel = endpoint.connect_lazy();
                let mut worker_client =
                    proto::worker_service_client::WorkerServiceClient::new(channel);

                let result = worker_client
                    .execute_task(tonic::Request::new(payload))
                    .await
                    .map_err(|e| {
                        tonic::Status::internal(format!("Worker failed: {}", e))
                    })?;

                println!("✅ [Router] Task completed by {}", addr);
                Ok(result)
            }
            None => Err(tonic::Status::unavailable(
                "No worker nodes registered. Start at least one worker binary first.",
            )),
        }
    }
}

// -----------------------------------------------------------------------------
// 🔒 Zero-Trust Security Layer (Application-Level Token Interceptor)
// -----------------------------------------------------------------------------
fn check_auth(req: tonic::Request<()>) -> std::result::Result<tonic::Request<()>, tonic::Status> {
    let required_token = "Bearer decentralized-core-handshake-2026";
    match req.metadata().get("authorization") {
        Some(t) if t.to_str().unwrap_or("") == required_token => Ok(req),
        _ => {
            println!("🛑 [Security] Rejected — invalid/missing token.");
            Err(tonic::Status::unauthenticated("Invalid cryptographic access token"))
        }
    }
}

// -----------------------------------------------------------------------------
// 🚀 Main Bootstrapper
// -----------------------------------------------------------------------------
#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync + 'static>> {
    let addr = "127.0.0.1:50051".parse()?;
    let orchestrator = MyOrchestrator::new();

    let server_cert = tokio::fs::read("certs/server.pem").await?;
    let server_key = tokio::fs::read("certs/server.key").await?;
    let server_identity = Identity::from_pem(server_cert, server_key);

    let client_ca_cert = tokio::fs::read("certs/ca.pem").await?;
    let client_ca = Certificate::from_pem(client_ca_cert);

    let tls_config = ServerTlsConfig::new()
        .identity(server_identity)
        .client_ca_root(client_ca);

    println!("📡 Zero-Trust AI Orchestrator listening on: {}", addr);
    println!("🔒 mTLS + gRPC-web enabled.");

    Server::builder()
        .accept_http1(true)
        .layer(GrpcWebLayer::new())
        .tls_config(tls_config)?
        .layer(tonic::service::interceptor(check_auth))
        .add_service(
            proto::orchestrator_service_server::OrchestratorServiceServer::new(orchestrator),
        )
        .serve(addr)
        .await?;

    Ok(())
}