import { WebSocketGateway, WebSocketServer, SubscribeMessage, MessageBody, OnGatewayConnection } from '@nestjs/websockets';
import { Server, Socket } from 'socket.io';
import { OrchestratorService } from './orchestrator.service';

@WebSocketGateway({ cors: { origin: '*' } })
export class OrchestratorGateway implements OnGatewayConnection {
  @WebSocketServer()
  server: Server;

  constructor(private readonly orchestratorService: OrchestratorService) {}

  handleConnection(client: Socket) {
    console.log('Browser connected: ' + client.id);
  }

  @SubscribeMessage('register_node')
  async handleRegisterNode(@MessageBody() data: { node_id: string }) {
    try {
      const result = await this.orchestratorService.registerNode(data.node_id);
      this.server.emit('node_registered', { success: true, data: result });
    } catch (err) {
      this.server.emit('node_registered', { success: false, error: err.message });
    }
  }

  @SubscribeMessage('dispatch_task')
  async handleDispatchTask(@MessageBody() data: { task_id: string; model_type: string }) {
    try {
      const result = await this.orchestratorService.dispatchTask(data.task_id, data.model_type);
      const wasmOutput = result.encrypted_output ? Buffer.from(result.encrypted_output).readInt32LE(0) : 0;
      this.server.emit('task_result', { success: true, data: { ...result, wasm_output: wasmOutput } });
    } catch (err) {
      this.server.emit('task_result', { success: false, error: err.message });
    }
  }

  @SubscribeMessage('stream_telemetry')
  handleStreamTelemetry() {
    this.orchestratorService.streamTelemetry(
      (pkg) => this.server.emit('telemetry_packet', pkg),
      (ack) => this.server.emit('telemetry_done', ack),
      (err) => this.server.emit('telemetry_error', { error: err.message }),
    );
  }
}
