# The Decentralized Zero-Trust AI Orchestrator

A production-grade, zero-trust AI task orchestration system built in Rust, Python, and TypeScript.

## Architecture
## Features

- Zero-trust security — mTLS 1.3 + bearer token authentication on every request
- gRPC service with 3 endpoints: node registration, telemetry streaming, task dispatch
- Worker node registry with round-robin load balancing
- WASM sandbox execution via wasmtime — fully isolated per-task
- NestJS management dashboard with real-time WebSocket updates
- Python mock AI agent client for testing

## Project Structure
## Prerequisites

- Rust (cargo)
- Python 3 + grpcio-tools
- Node.js + npm
- OpenSSL (for cert generation)

## Setup

### 1. Generate TLS certificates

`ash
mkdir certs && cd certs
openssl req -x509 -newkey rsa:4096 -days 365 -nodes -keyout ca.key -out ca.pem -subj "/CN=orchestrator-ca"
openssl req -newkey rsa:4096 -nodes -keyout server.key -out server.csr -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 365 -copy_extensions copy
openssl req -newkey rsa:4096 -nodes -keyout client.key -out client.csr -subj "/CN=worker-node-1"
openssl x509 -req -in client.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out client.pem -days 365
cd ..
`

### 2. Build Rust binaries

`ash
cargo build
`

### 3. Install dashboard dependencies

`ash
cd dashboard && npm install && cd ..
`

### 4. Generate Python stubs

`ash
python -m grpc_tools.protoc --proto_path=proto --python_out=. --grpc_python_out=. proto/orchestrator.proto
`

## Running

Open 4 separate terminals:

**Terminal 1 — Orchestrator:**
`ash
cargo run --bin decentralized-zero-trust-orchestrator
`

**Terminal 2 — Worker Node:**
`ash
cargo run --bin worker -- 50052 https://localhost:50051
`

**Terminal 3 — Dashboard:**
`ash
cd dashboard && npm start
`

**Terminal 4 — Python client (optional):**
`ash
python client.py
`

Then open http://localhost:3000 in your browser.

## Security Model

- Transport layer: mTLS 1.3 — all peers must present a certificate signed by the trusted CA
- Application layer: bearer token interceptor on every gRPC request
- Execution layer: WASM sandbox via wasmtime — tasks cannot access filesystem, network, or memory outside their sandbox

## Tech Stack

| Layer | Technology |
|---|---|
| Orchestrator | Rust, tonic, wasmtime |
| Worker | Rust, tonic, wasmtime |
| Dashboard | NestJS, Socket.io, TypeScript |
| Client | Python, grpcio |
| Transport | gRPC, mTLS 1.3 |
| Execution | WebAssembly (wasmtime) |
