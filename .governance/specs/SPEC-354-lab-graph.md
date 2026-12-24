# Active · #354 Standalone lab Graph

1. Match the standalone Go lab simulation.go profiles and dependency ordering.
   For api, show postgres, redis and nats as requirements and traefik and web
   as affected consumers. Keep provider-to-consumer edge direction.
2. Reuse the explicit offline service CPU, memory, port and health readings in
   Graph. Never derive telemetry or health from graph presence or adjacency.
   Live data remains scoped to admitted Core facts.
3. Check the inspector text and navigation in real terminal frames. Verify
   absence of simulated metrics for an identically named live service.
