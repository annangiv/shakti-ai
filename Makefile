.PHONY: help build up down restart logs clean test health shell exec stats

# Variables
COMPOSE := docker-compose
CONTAINER := shakti-ai
IMAGE := shakti-ai:latest

# Default target
help: ## Show this help message
	@echo "Shakti AI - Docker Management"
	@echo ""
	@echo "Usage: make [target]"
	@echo ""
	@echo "Available targets:"
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-15s %s\n", $$1, $$2}'

build: ## Build the Docker image
	@echo "🔨 Building Docker image..."
	$(COMPOSE) build --no-cache

build-fast: ## Build with cache (faster)
	@echo "⚡ Building Docker image with cache..."
	$(COMPOSE) build

up: ## Start the service
	@echo "🚀 Starting Shakti AI service..."
	$(COMPOSE) up -d
	@echo "✅ Service started! Waiting for health check..."
	@sleep 5
	@make health

down: ## Stop the service
	@echo "🛑 Stopping Shakti AI service..."
	$(COMPOSE) down

restart: ## Restart the service
	@echo "🔄 Restarting Shakti AI service..."
	$(COMPOSE) restart
	@sleep 5
	@make health

logs: ## Show service logs
	$(COMPOSE) logs -f $(CONTAINER)

logs-tail: ## Show last 100 lines of logs
	$(COMPOSE) logs --tail=100 $(CONTAINER)

health: ## Check service health
	@echo "🏥 Checking service health..."
	@curl -sf http://localhost:8080/health | jq . || echo "❌ Service is not healthy"

test-translate: ## Test translation endpoint
	@echo "🧪 Testing translation..."
	@curl -X POST http://localhost:8080/translate \
		-H "Content-Type: application/json" \
		-d '{"text":"Hello, how are you?","target_langs":["hindi","bengali"]}' | jq .

clear-cache: ## Clear translation cache
	@echo "🗑️  Clearing cache..."
	@curl -X POST http://localhost:8080/cache/clear | jq .

shell: ## Open shell in the container
	@echo "🐚 Opening shell in container..."
	$(COMPOSE) exec $(CONTAINER) /bin/bash

exec: ## Execute command in container (use CMD="your command")
	$(COMPOSE) exec $(CONTAINER) $(CMD)

stats: ## Show container stats
	@echo "📊 Container statistics:"
	@docker stats $(CONTAINER) --no-stream

inspect: ## Inspect container details
	@docker inspect $(CONTAINER) | jq .

ps: ## Show running containers
	$(COMPOSE) ps

clean: ## Stop and remove containers, networks, volumes
	@echo "🧹 Cleaning up..."
	$(COMPOSE) down -v
	@echo "✅ Cleanup complete"

clean-all: clean ## Clean everything including images
	@echo "🧹 Removing images..."
	@docker rmi $(IMAGE) 2>/dev/null || true
	@echo "✅ Full cleanup complete"

prune: ## Remove unused Docker resources
	@echo "🧹 Pruning Docker system..."
	@docker system prune -af --volumes
	@echo "✅ Prune complete"

dev: ## Start in development mode (with rebuild)
	@echo "🔧 Starting in development mode..."
	$(COMPOSE) up --build

prod: build up ## Build and start in production mode

# Backup and restore
backup-db: ## Backup the database
	@echo "💾 Backing up database..."
	@mkdir -p backups
	@docker cp $(CONTAINER):/app/languages.db backups/languages-$(shell date +%Y%m%d-%H%M%S).db
	@echo "✅ Database backed up to backups/"

restore-db: ## Restore database (use DB=path/to/backup.db)
	@echo "📥 Restoring database from $(DB)..."
	@docker cp $(DB) $(CONTAINER):/app/languages.db
	@make restart
	@echo "✅ Database restored"

# Monitoring
monitor: ## Start monitoring stack (Prometheus + Grafana)
	@echo "📊 Starting monitoring stack..."
	@echo "Prometheus will be available at http://localhost:9090"
	@echo "Grafana will be available at http://localhost:3000 (admin/admin)"
	# Uncomment the monitoring services in docker-compose.yml first!

# Installation checks
check-deps: ## Check if required dependencies are installed
	@echo "🔍 Checking dependencies..."
	@command -v docker >/dev/null 2>&1 || { echo "❌ Docker is not installed"; exit 1; }
	@command -v docker-compose >/dev/null 2>&1 || { echo "❌ Docker Compose is not installed"; exit 1; }
	@command -v curl >/dev/null 2>&1 || { echo "❌ curl is not installed"; exit 1; }
	@command -v jq >/dev/null 2>&1 || { echo "⚠️  jq is not installed (optional, but recommended)"; }
	@echo "✅ All dependencies are installed"

# Quick checks
info: ## Show service information
	@echo "📋 Shakti AI Service Information"
	@echo "================================"
	@echo "Container: $(CONTAINER)"
	@echo "Image: $(IMAGE)"
	@echo "Ports: 8080:8080"
	@echo ""
	@echo "Health endpoint: http://localhost:8080/health"
	@echo "Translate endpoint: http://localhost:8080/translate"
	@echo ""
	@$(COMPOSE) ps

# Installation
install: check-deps build up ## Full installation (check deps, build, start)
	@echo "✅ Installation complete!"
	@echo ""
	@echo "Service is running at http://localhost:8080"
	@echo "Try: make test-translate"

# Default target when running 'make' without arguments
.DEFAULT_GOAL := help