use tonic::transport::{Certificate, Identity};
use wasmtime::{Engine, Linker, Module, Store};

pub mod proto {
    tonic::include_proto!("orchestrator");
}

// -----------------------------------------------------------------------------
// 🔒 WASM Sandbox — isolated execution environment per task
// -----------------------------------------------------------------------------
fn execute_in_wasm_sandbox(
    node_id: &str,
    task_id: &str,
    wasm_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    println!("🔲 [{}] Initializing WASM sandbox for task: {}", node_id, task_id);

    let engine = Engine::default();

    // Accept both raw WASM binary and WAT text format
    let module = if wasm_bytes.starts_with(b"\0asm") {
        // Raw WASM binary
        Module::new(&engine, wasm_bytes)
            .map_err(|e| format!("WASM binary compilation failed: {}", e))?
    } else {
        // WAT text format — convert to string first
        let wat_str = std::str::from_utf8(wasm_bytes)
            .map_err(|e| format!("WAT is not valid UTF-8: {}", e))?;
        Module::new(&engine, wat_str)
            .map_err(|e| format!("WAT compilation failed: {}", e))?
    };

    let mut store = Store::new(&engine, ());
    let linker: Linker<()> = Linker::new(&engine);

    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| format!("WASM instantiation failed: {}", e))?;

    let run_func = instance
        .get_typed_func::<(), i32>(&mut store, "run")
        .map_err(|e| format!("WASM export `run` not found: {}", e))?;

    let result_code = run_func
        .call(&mut store, ())
        .map_err(|e| format!("WASM execution trap: {}", e))?;

    println!("🔲 [{}] WASM sandbox returned: {}", node_id, result_code);

    // Convert i32 result to 4 bytes little-endian
    let output = result_code.to_le_bytes().to_vec();
    println!("🔲 [{}] WASM raw output bytes: {:?}", node_id, output);

    Ok(output)
}

// -----------------------------------------------------------------------------
// 🔧 Worker Node gRPC Service
// -----------------------------------------------------------------------------
pub struct WorkerNode {
    node_id: String,
}

impl WorkerNode {
    fn new(node_id: String) -> Self {
        Self { node_id }
    }
}

#[tonic::async_trait]
impl proto::worker_service_server::WorkerService for WorkerNode {
    async fn execute_task(
        &self,
        request: tonic::Request<proto::TaskPayload>,
    ) -> std::result::Result<tonic::Response<proto::TaskResult>, tonic::Status> {
        let payload = request.into_inner();
        println!(
            "⚙️ [{}] Task received: {} (model: {})",
            self.node_id, payload.task_id, payload.required_model_type
        );

        let wasm_bytes = &payload.encrypted_instructions;

        if wasm_bytes.is_empty() {
            println!(
                "⚠️ [{}] No WASM payload in task {} — skipping sandbox.",
                self.node_id, payload.task_id
            );
            let mut reply = proto::TaskResult::default();
            reply.task_id = payload.task_id;
            reply.execution_success = true;
            reply.executing_node_id = self.node_id.clone();
            return Ok(tonic::Response::new(reply));
        }

        println!(
            "🔲 [{}] WASM payload received: {} bytes",
            self.node_id,
            wasm_bytes.len()
        );

        let node_id = self.node_id.clone();
        let task_id = payload.task_id.clone();
        let wasm_bytes = wasm_bytes.to_vec();

        let sandbox_result = tokio::task::spawn_blocking(move || {
            execute_in_wasm_sandbox(&node_id, &task_id, &wasm_bytes)
        })
        .await
        .map_err(|e| tonic::Status::internal(format!("Sandbox thread panicked: {}", e)))?;

        let mut reply = proto::TaskResult::default();
        reply.task_id = payload.task_id.clone();
        reply.executing_node_id = self.node_id.clone();

        match sandbox_result {
            Ok(output) => {
                println!(
                    "✅ [{}] Task {} completed. Output bytes: {:?}",
                    self.node_id, payload.task_id, output
                );
                reply.execution_success = true;
                reply.encrypted_output = output;
            }
            Err(e) => {
                println!("❌ [{}] WASM sandbox error: {}", self.node_id, e);
                reply.execution_success = false;
            }
        }

        Ok(tonic::Response::new(reply))
    }
}

// -----------------------------------------------------------------------------
// 🚀 Worker Bootstrapper
// Usage: cargo run --bin worker -- <port> <orchestrator_url>
// -----------------------------------------------------------------------------
#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync + 'static>> {
    let worker_port = std::env::args().nth(1).unwrap_or_else(|| "50052".to_string());
    let orchestrator_url = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "https://localhost:50051".to_string());

    let node_id = format!("worker-node-{}", worker_port);
    let worker_address = format!("127.0.0.1:{}", worker_port);
    let listen_addr = worker_address.parse()?;

    println!("🔧 [{}] Booting up on {}...", node_id, worker_address);

    let ca_cert = tokio::fs::read("certs/ca.pem").await?;
    let client_cert = tokio::fs::read("certs/client.pem").await?;
    let client_key = tokio::fs::read("certs/client.key").await?;

    let tls_client = tonic::transport::ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(ca_cert))
        .identity(Identity::from_pem(client_cert, client_key));

    let channel = tonic::transport::Channel::from_shared(orchestrator_url)?
        .tls_config(tls_client)?
        .connect()
        .await?;

    let mut orchestrator =
        proto::orchestrator_service_client::OrchestratorServiceClient::new(channel);

    let mut register_request = tonic::Request::new(proto::NodeIdentity {
        node_id: node_id.clone(),
        security_clearance_level: "3".to_string(),
        timestamp: 0,
        node_address: worker_address.clone(),
    });

    register_request
        .metadata_mut()
        .insert("authorization", "Bearer decentralized-core-handshake-2026".parse()?);

    let reg_response = orchestrator.register_node(register_request).await?;
    let reg = reg_response.into_inner();

    println!("✅ [{}] Registered with orchestrator.", node_id);
    println!("🗺️ [{}] Assigned cluster: {}", node_id, reg.assigned_cluster_routing_id);
    println!("📡 [{}] Worker server listening on {}", node_id, listen_addr);

    tonic::transport::Server::builder()
        .add_service(proto::worker_service_server::WorkerServiceServer::new(
            WorkerNode::new(node_id),
        ))
        .serve(listen_addr)
        .await?;

    Ok(())
}