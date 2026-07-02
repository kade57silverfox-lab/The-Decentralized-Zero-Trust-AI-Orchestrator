import { Injectable, OnModuleInit } from '@nestjs/common';
import * as grpc from '@grpc/grpc-js';
import * as protoLoader from '@grpc/proto-loader';
import * as fs from 'fs';

@Injectable()
export class OrchestratorService implements OnModuleInit {
  private client: any;
  private readonly token = 'Bearer decentralized-core-handshake-2026';

  onModuleInit() {
    const protoPath = 'C:/Users/kade5/The-Decentralized-Zero-Trust-AI-Orchestrator/proto/orchestrator.proto';
    const certsDir = 'C:/Users/kade5/The-Decentralized-Zero-Trust-AI-Orchestrator/certs';

    const packageDef = protoLoader.loadSync(protoPath, {
      keepCase: true, longs: String, enums: String, defaults: true, oneofs: true,
    });
    const grpcObj: any = grpc.loadPackageDefinition(packageDef);
    const credentials = grpc.credentials.createSsl(
      fs.readFileSync(certsDir + '/ca.pem'),
      fs.readFileSync(certsDir + '/client.key'),
      fs.readFileSync(certsDir + '/client.pem'),
    );
    this.client = new grpcObj.orchestrator.OrchestratorService('localhost:50051', credentials);
    console.log('Connected to Rust orchestrator via gRPC+mTLS');
  }

  private metadata(): grpc.Metadata {
    const meta = new grpc.Metadata();
    meta.add('authorization', this.token);
    return meta;
  }

  registerNode(nodeId: string): Promise<any> {
    return new Promise((resolve, reject) => {
      this.client.RegisterNode(
        { node_id: nodeId, security_clearance_level: '3', timestamp: Date.now(), node_address: '' },
        this.metadata(),
        (err: any, response: any) => { if (err) reject(err); else resolve(response); },
      );
    });
  }

  dispatchTask(taskId: string, modelType: string): Promise<any> {
    const wat = '(module (func (export "run") (result i32) i32.const 42))';
    return new Promise((resolve, reject) => {
      this.client.DispatchTask(
        { task_id: taskId, required_model_type: modelType, encrypted_instructions: Buffer.from(wat), cryptographic_signature: Buffer.from('dashboard-sig') },
        this.metadata(),
        (err: any, response: any) => { if (err) reject(err); else resolve(response); },
      );
    });
  }

  streamTelemetry(onPacket: (pkg: any) => void, onDone: (ack: any) => void, onError: (err: any) => void): void {
    const call = this.client.StreamTelemetry(this.metadata(), (err: any, ack: any) => {
      if (err) onError(err); else onDone(ack);
    });
    let i = 0;
    const interval = setInterval(() => {
      if (i >= 3) { clearInterval(interval); call.end(); return; }
      const pkg = { node_id: 'dashboard-node-' + (i + 1), cpu_utilization: 30.0 + i * 5, memory_usage_mb: 512 + i * 64, network_latency_ms: 5.0, packets_processed: 100 + i * 10, health_status: 'HEALTHY' };
      onPacket(pkg);
      call.write(pkg);
      i++;
    }, 1000);
  }
}
