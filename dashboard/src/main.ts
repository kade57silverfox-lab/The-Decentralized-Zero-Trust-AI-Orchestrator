import 'reflect-metadata';
import { NestFactory } from '@nestjs/core';
import { AppModule } from './app.module';
import { NestExpressApplication } from '@nestjs/platform-express';

async function bootstrap() {
  const app = await NestFactory.create<NestExpressApplication>(AppModule);
  app.enableCors({ origin: '*' });
  app.useStaticAssets('C:/Users/kade5/The-Decentralized-Zero-Trust-AI-Orchestrator/dashboard/public');
  await app.listen(3000);
  console.log('Dashboard running at http://localhost:3000');
}

bootstrap();
