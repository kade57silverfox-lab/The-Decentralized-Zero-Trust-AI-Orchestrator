import { Controller, Get, Post, Body } from '@nestjs/common';
import { OrchestratorService } from './orchestrator.service';

@Controller('api')
export class OrchestratorController {
  constructor(private readonly orchestratorService: OrchestratorService) {}

  @Post('register')
  async register(@Body() body: { node_id: string }) {
    return this.orchestratorService.registerNode(body.node_id);
  }

  @Post('dispatch')
  async dispatch(@Body() body: { task_id: string; model_type: string }) {
    return this.orchestratorService.dispatchTask(body.task_id, body.model_type);
  }

  @Get('health')
  health() {
    return { status: 'Dashboard online', timestamp: new Date().toISOString() };
  }
}
