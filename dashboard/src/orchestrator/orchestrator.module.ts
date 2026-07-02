import { Module } from '@nestjs/common';
import { OrchestratorService } from './orchestrator.service';
import { OrchestratorGateway } from './orchestrator.gateway';
import { OrchestratorController } from './orchestrator.controller';

@Module({
  providers: [OrchestratorService, OrchestratorGateway],
  controllers: [OrchestratorController],
})
export class OrchestratorModule {}
