import time
import grpc

try:
    import orchestrator_pb2
    import orchestrator_pb2_grpc
except ImportError:
    print("⏳ Compiling .proto file for Python client...")
    from grpc_tools import protoc
    protoc.main((
        '',
        '--proto_path=./proto',
        '--python_out=.',
        '--grpc_python_out=.',
        './proto/orchestrator.proto',
    ))
    import orchestrator_pb2
    import orchestrator_pb2_grpc


def load_credentials():
    with open("certs/ca.pem", "rb") as f:
        ca_cert = f.read()
    with open("certs/client.pem", "rb") as f:
        client_cert = f.read()
    with open("certs/client.key", "rb") as f:
        client_key = f.read()

    return grpc.ssl_channel_credentials(
        root_certificates=ca_cert,
        private_key=client_key,
        certificate_chain=client_cert,
    )


def generate_telemetry():
    for i in range(3):
        time.sleep(1)
        print(f"📊 Preparing Telemetry Package #{i+1}...")
        package = orchestrator_pb2.TelemetryPackage()
        package.node_id = str(f"edge-node-az-0{i+1}")
        package.cpu_utilization = float(42.5 + i)
        package.memory_usage_mb = int(1204 + (i * 10))
        package.health_status = str("OPERATIONAL")
        yield package


def build_test_wasm() -> bytes:
    """
    Sends WAT (WebAssembly Text Format) directly — wasmtime accepts both
    binary WASM and WAT text, so this is simpler and more debuggable
    than hand-encoding raw bytes.

    This module exports a single `run` function that returns 42.
    """
    wat = """
    (module
        (func (export "run") (result i32)
            i32.const 42
        )
    )
    """
    return wat.encode("utf-8")


def run():
    credentials = load_credentials()
    channel = grpc.secure_channel('localhost:50051', credentials)
    stub = orchestrator_pb2_grpc.OrchestratorServiceStub(channel)

    # -------------------------------------------------------------
    # 🛑 TEST 1: Unauthorized Request (Zero-Trust Gate Check)
    # -------------------------------------------------------------
    print("\n🔒 [Test 1] Attempting connection with an invalid token...")
    bad_metadata = [('authorization', 'Bearer invalid-intruder-token')]

    try:
        identity = orchestrator_pb2.NodeIdentity()
        identity.node_id = str("untrusted-node")
        identity.security_clearance_level = str("1")
        identity.node_address = ""

        stub.RegisterNode(identity, metadata=bad_metadata)
        print("❌ Failure: Server allowed unauthorized access!")
    except grpc.RpcError as e:
        if e.code() == grpc.StatusCode.UNAUTHENTICATED:
            print(f"✅ Success: Interceptor blocked request! Server replied: {e.details()}")
        else:
            print(f"⚠️ Unexpected error during Test 1: {e}")

    # -------------------------------------------------------------
    # 🔑 TEST 2: Authorized Request (Valid Perimeter Handshake)
    # -------------------------------------------------------------
    print("\n🔒 [Test 2] Attempting connection with valid credentials...")
    valid_metadata = [('authorization', 'Bearer decentralized-core-handshake-2026')]

    try:
        print("📝 Sending Registration Request...")
        identity_valid = orchestrator_pb2.NodeIdentity()
        identity_valid.node_id = str("edge-node-az-05")
        identity_valid.security_clearance_level = str("3")
        identity_valid.node_address = ""

        response = stub.RegisterNode(identity_valid, metadata=valid_metadata)
        print(f"✅ Access Granted! Token Issued: {response.session_token}")
        print(f"🗺️ Assigned Cluster Routing ID: {response.assigned_cluster_routing_id}")

        print("\n📡 Initializing Telemetry Stream Pipeline...")
        stream_response = stub.StreamTelemetry(generate_telemetry(), metadata=valid_metadata)
        print(f"✅ Stream Closed by Core. Ack Delivery Status: {stream_response.delivery_success}")

        # -------------------------------------------------------------
        # ⚙️ TEST 3: Task Dispatch with WAT WASM payload
        # -------------------------------------------------------------
        print("\n⚙️ [Test 3] Dispatching WASM task to worker node...")
        wasm_bytes = build_test_wasm()
        print(f"🔲 WAT module size: {len(wasm_bytes)} bytes")

        task = orchestrator_pb2.TaskPayload()
        task.task_id = "task-wasm-001"
        task.required_model_type = "llama3"
        task.encrypted_instructions = wasm_bytes
        task.cryptographic_signature = b"fake-signature"

        result = stub.DispatchTask(task, metadata=valid_metadata)
        output_int = int.from_bytes(result.encrypted_output, byteorder='little') \
            if result.encrypted_output else 0
        print(f"✅ WASM Task Result:")
        print(f"   task_id        = {result.task_id}")
        print(f"   success        = {result.execution_success}")
        print(f"   executed_by    = {result.executing_node_id}")
        print(f"   wasm_output    = {output_int} (expected 42)")

    except grpc.RpcError as e:
        print(f"❌ Failed: {e.details()}")


if __name__ == '__main__':
    run()