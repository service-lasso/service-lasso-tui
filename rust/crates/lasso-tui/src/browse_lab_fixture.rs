//! Explicit offline fixture exported from sibling Rust Lab initial state.
use super::*;
#[rustfmt::skip]
pub(super) fn rows(page: BrowsePage) -> Vec<Record> {
 let rows: &[(&str,&str,&str,&str,&str,&str,&str)] = match page {
 BrowsePage::LiveLogs => &[
 ("12:00:00 redis","Slow command · GET session:* took 86 ms","WARN","12:00:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:58 postgres","Checkpoint complete · 148 buffers written","INFO","11:59:58  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:59:56 scheduler","Next run scheduled in 60 s","INFO","11:59:56  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:59:54 auth","Session validated · realm local","INFO","11:59:54  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:59:52 worker","Job sync_catalog completed in 241 ms","INFO","11:59:52  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:59:50 api","GET /v1/services  200 OK  14 ms","INFO","11:59:50  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:59:48 web","GET /dashboard  200 OK  18 ms","INFO","11:59:48  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:59:46 traefik","GET /health  200 OK  4 ms","INFO","11:59:46  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:59:44 traefik","GET /health  200 OK  4 ms","INFO","11:59:44  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:59:42 collector","Exported 128 spans to local sink","INFO","11:59:42  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:59:40 nats","Delivered 64 messages · queue drained","INFO","11:59:40  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:59:38 mongo","WiredTiger checkpoint completed","INFO","11:59:38  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:59:36 redis","Slow command · GET session:* took 86 ms","WARN","11:59:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:34 postgres","Checkpoint complete · 148 buffers written","INFO","11:59:34  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:59:32 scheduler","Next run scheduled in 60 s","INFO","11:59:32  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:59:30 auth","Session validated · realm local","INFO","11:59:30  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:59:28 worker","Job sync_catalog completed in 241 ms","INFO","11:59:28  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:59:26 api","GET /v1/services  200 OK  14 ms","INFO","11:59:26  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:59:24 web","GET /dashboard  200 OK  18 ms","INFO","11:59:24  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:59:22 traefik","GET /health  200 OK  4 ms","INFO","11:59:22  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:59:20 traefik","GET /health  200 OK  4 ms","INFO","11:59:20  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:59:18 collector","Exported 128 spans to local sink","INFO","11:59:18  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:59:16 nats","Delivered 64 messages · queue drained","INFO","11:59:16  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:59:14 mongo","WiredTiger checkpoint completed","INFO","11:59:14  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:59:12 redis","Slow command · GET session:* took 86 ms","WARN","11:59:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:10 postgres","Checkpoint complete · 148 buffers written","INFO","11:59:10  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:59:08 scheduler","Next run scheduled in 60 s","INFO","11:59:08  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:59:06 auth","Session validated · realm local","INFO","11:59:06  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:59:06 grafana","Stopped by operator","INFO","11:59:06  grafana  INFO\n\nStopped by operator","Open Logs","direct:inspect:grafana:Logs",""),
 ("11:59:04 worker","Job sync_catalog completed in 241 ms","INFO","11:59:04  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:59:04 collector","Health check passed","INFO","11:59:04  collector  INFO\n\nHealth check passed","Open Logs","direct:inspect:collector:Logs",""),
 ("11:59:02 api","GET /v1/services  200 OK  14 ms","INFO","11:59:02  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:59:02 nats","Health check passed","INFO","11:59:02  nats  INFO\n\nHealth check passed","Open Logs","direct:inspect:nats:Logs",""),
 ("11:59:00 web","GET /dashboard  200 OK  18 ms","INFO","11:59:00  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:59:00 mongo","Health check passed","INFO","11:59:00  mongo  INFO\n\nHealth check passed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:58:58 traefik","GET /health  200 OK  4 ms","INFO","11:58:58  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:58 redis","High latency · 86 ms","INFO","11:58:58  redis  INFO\n\nHigh latency · 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:56 traefik","GET /health  200 OK  4 ms","INFO","11:58:56  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:56 postgres","Health check passed","INFO","11:58:56  postgres  INFO\n\nHealth check passed","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:58:54 collector","Exported 128 spans to local sink","INFO","11:58:54  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:58:54 scheduler","Health check passed","INFO","11:58:54  scheduler  INFO\n\nHealth check passed","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:58:52 nats","Delivered 64 messages · queue drained","INFO","11:58:52  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:58:52 auth","Health check passed","INFO","11:58:52  auth  INFO\n\nHealth check passed","Open Logs","direct:inspect:auth:Logs",""),
 ("11:58:50 mongo","WiredTiger checkpoint completed","INFO","11:58:50  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:58:50 worker","Health check passed","INFO","11:58:50  worker  INFO\n\nHealth check passed","Open Logs","direct:inspect:worker:Logs",""),
 ("11:58:48 redis","Slow command · GET session:* took 86 ms","WARN","11:58:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:48 api","Health check passed","INFO","11:58:48  api  INFO\n\nHealth check passed","Open Logs","direct:inspect:api:Logs",""),
 ("11:58:46 postgres","Checkpoint complete · 148 buffers written","INFO","11:58:46  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:58:46 web","Health check passed","INFO","11:58:46  web  INFO\n\nHealth check passed","Open Logs","direct:inspect:web:Logs",""),
 ("11:58:44 scheduler","Next run scheduled in 60 s","INFO","11:58:44  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:58:44 traefik","Health check passed","INFO","11:58:44  traefik  INFO\n\nHealth check passed","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:42 auth","Session validated · realm local","INFO","11:58:42  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:58:40 worker","Job sync_catalog completed in 241 ms","INFO","11:58:40  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:58:38 api","GET /v1/services  200 OK  14 ms","INFO","11:58:38  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:58:36 web","GET /dashboard  200 OK  18 ms","INFO","11:58:36  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:58:34 traefik","GET /health  200 OK  4 ms","INFO","11:58:34  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:32 traefik","GET /health  200 OK  4 ms","INFO","11:58:32  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:30 collector","Exported 128 spans to local sink","INFO","11:58:30  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:58:28 nats","Delivered 64 messages · queue drained","INFO","11:58:28  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:58:26 mongo","WiredTiger checkpoint completed","INFO","11:58:26  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:58:24 redis","Slow command · GET session:* took 86 ms","WARN","11:58:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:22 postgres","Checkpoint complete · 148 buffers written","INFO","11:58:22  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:58:20 scheduler","Next run scheduled in 60 s","INFO","11:58:20  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:58:18 auth","Session validated · realm local","INFO","11:58:18  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:58:16 worker","Job sync_catalog completed in 241 ms","INFO","11:58:16  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:58:14 api","GET /v1/services  200 OK  14 ms","INFO","11:58:14  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:58:12 web","GET /dashboard  200 OK  18 ms","INFO","11:58:12  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:58:10 traefik","GET /health  200 OK  4 ms","INFO","11:58:10  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:08 traefik","GET /health  200 OK  4 ms","INFO","11:58:08  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:06 collector","Exported 128 spans to local sink","INFO","11:58:06  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:58:04 nats","Delivered 64 messages · queue drained","INFO","11:58:04  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:58:02 mongo","WiredTiger checkpoint completed","INFO","11:58:02  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:58:00 redis","Slow command · GET session:* took 86 ms","WARN","11:58:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:57:58 postgres","Checkpoint complete · 148 buffers written","INFO","11:57:58  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:57:56 scheduler","Next run scheduled in 60 s","INFO","11:57:56  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:57:54 auth","Session validated · realm local","INFO","11:57:54  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:57:52 worker","Job sync_catalog completed in 241 ms","INFO","11:57:52  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:57:50 api","GET /v1/services  200 OK  14 ms","INFO","11:57:50  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:57:48 web","GET /dashboard  200 OK  18 ms","INFO","11:57:48  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:57:46 traefik","GET /health  200 OK  4 ms","INFO","11:57:46  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:57:44 traefik","GET /health  200 OK  4 ms","INFO","11:57:44  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:57:42 collector","Exported 128 spans to local sink","INFO","11:57:42  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:57:40 nats","Delivered 64 messages · queue drained","INFO","11:57:40  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:57:38 mongo","WiredTiger checkpoint completed","INFO","11:57:38  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:57:36 redis","Slow command · GET session:* took 86 ms","WARN","11:57:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:57:34 postgres","Checkpoint complete · 148 buffers written","INFO","11:57:34  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:57:32 scheduler","Next run scheduled in 60 s","INFO","11:57:32  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:57:30 auth","Session validated · realm local","INFO","11:57:30  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:57:28 worker","Job sync_catalog completed in 241 ms","INFO","11:57:28  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:57:26 api","GET /v1/services  200 OK  14 ms","INFO","11:57:26  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:57:24 web","GET /dashboard  200 OK  18 ms","INFO","11:57:24  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:57:22 traefik","GET /health  200 OK  4 ms","INFO","11:57:22  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:57:20 traefik","GET /health  200 OK  4 ms","INFO","11:57:20  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:57:18 collector","Exported 128 spans to local sink","INFO","11:57:18  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:57:16 nats","Delivered 64 messages · queue drained","INFO","11:57:16  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:57:14 mongo","WiredTiger checkpoint completed","INFO","11:57:14  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:57:12 redis","Slow command · GET session:* took 86 ms","WARN","11:57:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:57:10 postgres","Checkpoint complete · 148 buffers written","INFO","11:57:10  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:57:08 scheduler","Next run scheduled in 60 s","INFO","11:57:08  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:57:06 auth","Session validated · realm local","INFO","11:57:06  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:57:04 worker","Job sync_catalog completed in 241 ms","INFO","11:57:04  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:57:02 api","GET /v1/services  200 OK  14 ms","INFO","11:57:02  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:57:00 web","GET /dashboard  200 OK  18 ms","INFO","11:57:00  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:56:58 traefik","GET /health  200 OK  4 ms","INFO","11:56:58  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:56:56 traefik","GET /health  200 OK  4 ms","INFO","11:56:56  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:56:54 collector","Exported 128 spans to local sink","INFO","11:56:54  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:56:52 nats","Delivered 64 messages · queue drained","INFO","11:56:52  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:56:50 mongo","WiredTiger checkpoint completed","INFO","11:56:50  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:56:48 redis","Slow command · GET session:* took 86 ms","WARN","11:56:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:56:46 postgres","Checkpoint complete · 148 buffers written","INFO","11:56:46  postgres  INFO\n\nCheckpoint complete · 148 buffers written","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:56:44 scheduler","Next run scheduled in 60 s","INFO","11:56:44  scheduler  INFO\n\nNext run scheduled in 60 s","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:56:42 auth","Session validated · realm local","INFO","11:56:42  auth  INFO\n\nSession validated · realm local","Open Logs","direct:inspect:auth:Logs",""),
 ("11:56:40 worker","Job sync_catalog completed in 241 ms","INFO","11:56:40  worker  INFO\n\nJob sync_catalog completed in 241 ms","Open Logs","direct:inspect:worker:Logs",""),
 ("11:56:38 api","GET /v1/services  200 OK  14 ms","INFO","11:56:38  api  INFO\n\nGET /v1/services  200 OK  14 ms","Open Logs","direct:inspect:api:Logs",""),
 ("11:56:36 web","GET /dashboard  200 OK  18 ms","INFO","11:56:36  web  INFO\n\nGET /dashboard  200 OK  18 ms","Open Logs","direct:inspect:web:Logs",""),
 ("11:56:34 traefik","GET /health  200 OK  4 ms","INFO","11:56:34  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:56:32 traefik","GET /health  200 OK  4 ms","INFO","11:56:32  traefik  INFO\n\nGET /health  200 OK  4 ms","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:56:30 collector","Exported 128 spans to local sink","INFO","11:56:30  collector  INFO\n\nExported 128 spans to local sink","Open Logs","direct:inspect:collector:Logs",""),
 ("11:56:28 nats","Delivered 64 messages · queue drained","INFO","11:56:28  nats  INFO\n\nDelivered 64 messages · queue drained","Open Logs","direct:inspect:nats:Logs",""),
 ("11:56:26 mongo","WiredTiger checkpoint completed","INFO","11:56:26  mongo  INFO\n\nWiredTiger checkpoint completed","Open Logs","direct:inspect:mongo:Logs",""),
 ],
 BrowsePage::Events => &[
 ("12:00:00 redis","Slow command · GET session:* took 86 ms","WARN","12:00:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:36 redis","Slow command · GET session:* took 86 ms","WARN","11:59:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:12 redis","Slow command · GET session:* took 86 ms","WARN","11:59:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:59:06 grafana","Stopped by operator","INFO","11:59:06  grafana  INFO\n\nStopped by operator","Open Logs","direct:inspect:grafana:Logs",""),
 ("11:59:04 collector","Health check passed","INFO","11:59:04  collector  INFO\n\nHealth check passed","Open Logs","direct:inspect:collector:Logs",""),
 ("11:59:02 nats","Health check passed","INFO","11:59:02  nats  INFO\n\nHealth check passed","Open Logs","direct:inspect:nats:Logs",""),
 ("11:59:00 mongo","Health check passed","INFO","11:59:00  mongo  INFO\n\nHealth check passed","Open Logs","direct:inspect:mongo:Logs",""),
 ("11:58:58 redis","High latency · 86 ms","INFO","11:58:58  redis  INFO\n\nHigh latency · 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:56 postgres","Health check passed","INFO","11:58:56  postgres  INFO\n\nHealth check passed","Open Logs","direct:inspect:postgres:Logs",""),
 ("11:58:54 scheduler","Health check passed","INFO","11:58:54  scheduler  INFO\n\nHealth check passed","Open Logs","direct:inspect:scheduler:Logs",""),
 ("11:58:52 auth","Health check passed","INFO","11:58:52  auth  INFO\n\nHealth check passed","Open Logs","direct:inspect:auth:Logs",""),
 ("11:58:50 worker","Health check passed","INFO","11:58:50  worker  INFO\n\nHealth check passed","Open Logs","direct:inspect:worker:Logs",""),
 ("11:58:48 redis","Slow command · GET session:* took 86 ms","WARN","11:58:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:48 api","Health check passed","INFO","11:58:48  api  INFO\n\nHealth check passed","Open Logs","direct:inspect:api:Logs",""),
 ("11:58:46 web","Health check passed","INFO","11:58:46  web  INFO\n\nHealth check passed","Open Logs","direct:inspect:web:Logs",""),
 ("11:58:44 traefik","Health check passed","INFO","11:58:44  traefik  INFO\n\nHealth check passed","Open Logs","direct:inspect:traefik:Logs",""),
 ("11:58:24 redis","Slow command · GET session:* took 86 ms","WARN","11:58:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:58:00 redis","Slow command · GET session:* took 86 ms","WARN","11:58:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:57:36 redis","Slow command · GET session:* took 86 ms","WARN","11:57:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:57:12 redis","Slow command · GET session:* took 86 ms","WARN","11:57:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:56:48 redis","Slow command · GET session:* took 86 ms","WARN","11:56:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:56:24 redis","Slow command · GET session:* took 86 ms","WARN","11:56:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:56:00 redis","Slow command · GET session:* took 86 ms","WARN","11:56:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:55:36 redis","Slow command · GET session:* took 86 ms","WARN","11:55:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:55:12 redis","Slow command · GET session:* took 86 ms","WARN","11:55:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:54:48 redis","Slow command · GET session:* took 86 ms","WARN","11:54:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:54:24 redis","Slow command · GET session:* took 86 ms","WARN","11:54:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:54:00 redis","Slow command · GET session:* took 86 ms","WARN","11:54:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:53:36 redis","Slow command · GET session:* took 86 ms","WARN","11:53:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:53:12 redis","Slow command · GET session:* took 86 ms","WARN","11:53:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:52:48 redis","Slow command · GET session:* took 86 ms","WARN","11:52:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:52:24 redis","Slow command · GET session:* took 86 ms","WARN","11:52:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:52:00 redis","Slow command · GET session:* took 86 ms","WARN","11:52:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:51:36 redis","Slow command · GET session:* took 86 ms","WARN","11:51:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:51:12 redis","Slow command · GET session:* took 86 ms","WARN","11:51:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:50:48 redis","Slow command · GET session:* took 86 ms","WARN","11:50:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:50:24 redis","Slow command · GET session:* took 86 ms","WARN","11:50:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:50:00 redis","Slow command · GET session:* took 86 ms","WARN","11:50:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:49:36 redis","Slow command · GET session:* took 86 ms","WARN","11:49:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:49:12 redis","Slow command · GET session:* took 86 ms","WARN","11:49:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:48:48 redis","Slow command · GET session:* took 86 ms","WARN","11:48:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:48:24 redis","Slow command · GET session:* took 86 ms","WARN","11:48:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:48:00 redis","Slow command · GET session:* took 86 ms","WARN","11:48:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:47:36 redis","Slow command · GET session:* took 86 ms","WARN","11:47:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:47:12 redis","Slow command · GET session:* took 86 ms","WARN","11:47:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:46:48 redis","Slow command · GET session:* took 86 ms","WARN","11:46:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:46:24 redis","Slow command · GET session:* took 86 ms","WARN","11:46:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:46:00 redis","Slow command · GET session:* took 86 ms","WARN","11:46:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:45:36 redis","Slow command · GET session:* took 86 ms","WARN","11:45:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:45:12 redis","Slow command · GET session:* took 86 ms","WARN","11:45:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:44:48 redis","Slow command · GET session:* took 86 ms","WARN","11:44:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:44:24 redis","Slow command · GET session:* took 86 ms","WARN","11:44:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:44:00 redis","Slow command · GET session:* took 86 ms","WARN","11:44:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:43:36 redis","Slow command · GET session:* took 86 ms","WARN","11:43:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:43:12 redis","Slow command · GET session:* took 86 ms","WARN","11:43:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:42:48 redis","Slow command · GET session:* took 86 ms","WARN","11:42:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:42:24 redis","Slow command · GET session:* took 86 ms","WARN","11:42:24  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:42:00 redis","Slow command · GET session:* took 86 ms","WARN","11:42:00  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:41:36 redis","Slow command · GET session:* took 86 ms","WARN","11:41:36  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:41:12 redis","Slow command · GET session:* took 86 ms","WARN","11:41:12  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ("11:40:48 redis","Slow command · GET session:* took 86 ms","WARN","11:40:48  redis  WARN\n\nSlow command · GET session:* took 86 ms","Open Logs","direct:inspect:redis:Logs",""),
 ],
 BrowsePage::Operations => &[
 ("Operation centre","Session","idle","Open Stack and select a service to begin.","Stack","go:1:Services",""),
 ],
 BrowsePage::Inbox => &[
 ("Latency alert","redis","unread","GET session:* exceeded 50 ms. A sample took 86 ms.\n\nredis · degraded","Mark read","direct:set:redis:inbox:redis=read",""),
 ("Service stopped","grafana","unread","Monitoring stopped by an operator. Collection can continue.\n\ngrafana · stopped","Mark read","direct:set:grafana:inbox:grafana=read",""),
 ("Backup ready","postgres","unread","Nightly configuration snapshot verified. Retention period is 14 days.\n\npostgres · healthy","Mark read","direct:set:postgres:inbox:postgres=read",""),
 ("Export complete","collector","unread","The local sink accepted a batch of 128 telemetry spans.\n\ncollector · healthy","Mark read","direct:set:collector:inbox:collector=read",""),
 ],
 BrowsePage::Queue => &[
 ("restart redis","Lifecycle","pending","Clear the high latency condition. Cached reads may pause briefly.\n\nCurrent status · degraded","Review plan","queue:redis:restart",""),
 ("start grafana","Lifecycle","pending","Restore the monitoring dashboard on port 3001.\n\nCurrent status · stopped","Review plan","queue:grafana:start",""),
 ("restart worker","Lifecycle","pending","Recycle after configuration changes. New jobs will wait.\n\nCurrent status · healthy","Review plan","queue:worker:restart",""),
 ],
 BrowsePage::History => &[
 ("grafana","Stopped by operator","11:59:06","11:59:06  grafana  INFO\n\nStopped by operator","Open Operation history","direct:inspect:grafana:Operation history","Monitoring dashboards"),
 ("collector","Health check passed","11:59:04","11:59:04  collector  INFO\n\nHealth check passed","Open Operation history","direct:inspect:collector:Operation history","Telemetry pipeline"),
 ("nats","Health check passed","11:59:02","11:59:02  nats  INFO\n\nHealth check passed","Open Operation history","direct:inspect:nats:Operation history","Message broker"),
 ("mongo","Health check passed","11:59:00","11:59:00  mongo  INFO\n\nHealth check passed","Open Operation history","direct:inspect:mongo:Operation history","Document database"),
 ("redis","High latency · 86 ms","11:58:58","11:58:58  redis  INFO\n\nHigh latency · 86 ms","Open Operation history","direct:inspect:redis:Operation history","In-memory cache"),
 ("postgres","Health check passed","11:58:56","11:58:56  postgres  INFO\n\nHealth check passed","Open Operation history","direct:inspect:postgres:Operation history","SQL database"),
 ("scheduler","Health check passed","11:58:54","11:58:54  scheduler  INFO\n\nHealth check passed","Open Operation history","direct:inspect:scheduler:Operation history","Task scheduling"),
 ("auth","Health check passed","11:58:52","11:58:52  auth  INFO\n\nHealth check passed","Open Operation history","direct:inspect:auth:Operation history","Identity & access"),
 ("worker","Health check passed","11:58:50","11:58:50  worker  INFO\n\nHealth check passed","Open Operation history","direct:inspect:worker:Operation history","Background jobs"),
 ("api","Health check passed","11:58:48","11:58:48  api  INFO\n\nHealth check passed","Open Operation history","direct:inspect:api:Operation history","Application API"),
 ("web","Health check passed","11:58:46","11:58:46  web  INFO\n\nHealth check passed","Open Operation history","direct:inspect:web:Operation history","Web dashboard"),
 ("traefik","Health check passed","11:58:44","11:58:44  traefik  INFO\n\nHealth check passed","Open Operation history","direct:inspect:traefik:Operation history","Reverse proxy"),
 ],
 BrowsePage::Audit => &[
 ("grafana","Stopped by operator","recorded","11:59:06  grafana  INFO\n\nStopped by operator\n\nSession   lab-01\nChannel   local simulation","Open Operation history","direct:inspect:grafana:Operation history","Monitoring dashboards"),
 ],
 BrowsePage::Catalog => &[
 ("prometheus","3.2.1","available","Metrics collection and time-series storage\n\nPackage   lasso/prometheus\nVersion   3.2.1\nSource    stable\nSignature Verified\n\nStage the package locally, then configure and start it from Installed.","Install","set:prometheus:pkg:prometheus=installed","Metrics storage"),
 ("minio","2025.02.28","available","S3-compatible object storage\n\nPackage   lasso/minio\nVersion   2025.02.28\nSource    stable\nSignature Verified\n\nStage the package locally, then configure and start it from Installed.","Install","set:minio:pkg:minio=installed","Object storage"),
 ("pgadmin","9.0","available","PostgreSQL administration console\n\nPackage   lasso/pgadmin\nVersion   9.0\nSource    stable\nSignature Verified\n\nStage the package locally, then configure and start it from Installed.","Install","set:pgadmin:pkg:pgadmin=installed","Postgres console"),
 ("traefik","3.3.4","installed","Runtime service · localhost:443\nProcess · healthy\n\nPackage   lasso/traefik\nVersion   3.3.4\nSource    stable\nSignature Verified","Open Summary","direct:inspect:traefik:Summary","Reverse proxy"),
 ("web","2.8.1","installed","Runtime service · localhost:3000\nProcess · healthy\n\nPackage   lasso/web\nVersion   2.8.1\nSource    stable\nSignature Verified","Open Summary","direct:inspect:web:Summary","Web dashboard"),
 ("api","2.8.1","installed","Runtime service · localhost:8080\nProcess · healthy\n\nPackage   lasso/api\nVersion   2.8.1\nSource    stable\nSignature Verified\n\nUpdate · 2.8.1 → 2.8.2","Open Summary","direct:inspect:api:Summary","Application API"),
 ("worker","2.8.1","installed","Runtime service · localhost:8081\nProcess · healthy\n\nPackage   lasso/worker\nVersion   2.8.1\nSource    stable\nSignature Verified\n\nUpdate · 2.8.1 → 2.8.2","Open Summary","direct:inspect:worker:Summary","Background jobs"),
 ("auth","26.1.2","installed","Runtime service · localhost:8443\nProcess · healthy\n\nPackage   lasso/auth\nVersion   26.1.2\nSource    stable\nSignature Verified","Open Summary","direct:inspect:auth:Summary","Identity & access"),
 ("scheduler","1.9.0","installed","Runtime service · localhost:9091\nProcess · healthy\n\nPackage   lasso/scheduler\nVersion   1.9.0\nSource    stable\nSignature Verified","Open Summary","direct:inspect:scheduler:Summary","Task scheduling"),
 ("postgres","16.6","installed","Runtime service · localhost:5432\nProcess · healthy\n\nPackage   lasso/postgres\nVersion   16.6\nSource    stable\nSignature Verified\n\nUpdate · 16.6 → 16.7","Open Summary","direct:inspect:postgres:Summary","SQL database"),
 ("redis","7.4.2","installed","Runtime service · localhost:6379\nProcess · degraded\n\nPackage   lasso/redis\nVersion   7.4.2\nSource    stable\nSignature Verified\n\nUpdate · 7.4.2 → 7.4.3","Open Summary","direct:inspect:redis:Summary","In-memory cache"),
 ("mongo","8.0.4","installed","Runtime service · localhost:27017\nProcess · healthy\n\nPackage   lasso/mongo\nVersion   8.0.4\nSource    stable\nSignature Verified","Open Summary","direct:inspect:mongo:Summary","Document database"),
 ("nats","2.10.24","installed","Runtime service · localhost:4222\nProcess · healthy\n\nPackage   lasso/nats\nVersion   2.10.24\nSource    stable\nSignature Verified","Open Summary","direct:inspect:nats:Summary","Message broker"),
 ("collector","0.117.0","installed","Runtime service · localhost:4317\nProcess · healthy\n\nPackage   lasso/collector\nVersion   0.117.0\nSource    stable\nSignature Verified","Open Summary","direct:inspect:collector:Summary","Telemetry pipeline"),
 ("grafana","11.4.0","installed","Runtime service · localhost:3001\nProcess · stopped\n\nPackage   lasso/grafana\nVersion   11.4.0\nSource    stable\nSignature Verified\n\nUpdate · 11.4.0 → 11.5.2","Open Summary","direct:inspect:grafana:Summary","Monitoring dashboards"),
 ],
 BrowsePage::Installed => &[
 ("traefik","3.3.4","installed","Runtime service · localhost:443\nProcess · healthy\n\nPackage   lasso/traefik\nVersion   3.3.4\nSource    stable\nSignature Verified","Open Summary","direct:inspect:traefik:Summary","Reverse proxy"),
 ("web","2.8.1","installed","Runtime service · localhost:3000\nProcess · healthy\n\nPackage   lasso/web\nVersion   2.8.1\nSource    stable\nSignature Verified","Open Summary","direct:inspect:web:Summary","Web dashboard"),
 ("api","2.8.1","installed","Runtime service · localhost:8080\nProcess · healthy\n\nPackage   lasso/api\nVersion   2.8.1\nSource    stable\nSignature Verified\n\nUpdate · 2.8.1 → 2.8.2","Open Summary","direct:inspect:api:Summary","Application API"),
 ("worker","2.8.1","installed","Runtime service · localhost:8081\nProcess · healthy\n\nPackage   lasso/worker\nVersion   2.8.1\nSource    stable\nSignature Verified\n\nUpdate · 2.8.1 → 2.8.2","Open Summary","direct:inspect:worker:Summary","Background jobs"),
 ("auth","26.1.2","installed","Runtime service · localhost:8443\nProcess · healthy\n\nPackage   lasso/auth\nVersion   26.1.2\nSource    stable\nSignature Verified","Open Summary","direct:inspect:auth:Summary","Identity & access"),
 ("scheduler","1.9.0","installed","Runtime service · localhost:9091\nProcess · healthy\n\nPackage   lasso/scheduler\nVersion   1.9.0\nSource    stable\nSignature Verified","Open Summary","direct:inspect:scheduler:Summary","Task scheduling"),
 ("postgres","16.6","installed","Runtime service · localhost:5432\nProcess · healthy\n\nPackage   lasso/postgres\nVersion   16.6\nSource    stable\nSignature Verified\n\nUpdate · 16.6 → 16.7","Open Summary","direct:inspect:postgres:Summary","SQL database"),
 ("redis","7.4.2","installed","Runtime service · localhost:6379\nProcess · degraded\n\nPackage   lasso/redis\nVersion   7.4.2\nSource    stable\nSignature Verified\n\nUpdate · 7.4.2 → 7.4.3","Open Summary","direct:inspect:redis:Summary","In-memory cache"),
 ("mongo","8.0.4","installed","Runtime service · localhost:27017\nProcess · healthy\n\nPackage   lasso/mongo\nVersion   8.0.4\nSource    stable\nSignature Verified","Open Summary","direct:inspect:mongo:Summary","Document database"),
 ("nats","2.10.24","installed","Runtime service · localhost:4222\nProcess · healthy\n\nPackage   lasso/nats\nVersion   2.10.24\nSource    stable\nSignature Verified","Open Summary","direct:inspect:nats:Summary","Message broker"),
 ("collector","0.117.0","installed","Runtime service · localhost:4317\nProcess · healthy\n\nPackage   lasso/collector\nVersion   0.117.0\nSource    stable\nSignature Verified","Open Summary","direct:inspect:collector:Summary","Telemetry pipeline"),
 ("grafana","11.4.0","installed","Runtime service · localhost:3001\nProcess · stopped\n\nPackage   lasso/grafana\nVersion   11.4.0\nSource    stable\nSignature Verified\n\nUpdate · 11.4.0 → 11.5.2","Open Summary","direct:inspect:grafana:Summary","Monitoring dashboards"),
 ],
 BrowsePage::Updates => &[
 ("api","2.8.1 → 2.8.2","update","lasso/api\n2.8.1 → 2.8.2\n\nVerified stable release. Apply this in-place upgrade?","Apply update","upgrade:api:2.8.2","Application API"),
 ("worker","2.8.1 → 2.8.2","update","lasso/worker\n2.8.1 → 2.8.2\n\nVerified stable release. Apply this in-place upgrade?","Apply update","upgrade:worker:2.8.2","Background jobs"),
 ("postgres","16.6 → 16.7","update","lasso/postgres\n16.6 → 16.7\n\nVerified stable release. Apply this in-place upgrade?","Apply update","upgrade:postgres:16.7","SQL database"),
 ("redis","7.4.2 → 7.4.3","update","lasso/redis\n7.4.2 → 7.4.3\n\nVerified stable release. Apply this in-place upgrade?","Apply update","upgrade:redis:7.4.3","In-memory cache"),
 ("grafana","11.4.0 → 11.5.2","update","lasso/grafana\n11.4.0 → 11.5.2\n\nVerified stable release. Apply this in-place upgrade?","Apply update","upgrade:grafana:11.5.2","Monitoring dashboards"),
 ],
 BrowsePage::Register => &[
 ("meilisearch","1.13.0","approved","Full-text search index\n\nPackage   lasso/meilisearch\nVersion   1.13.0\nSource    community\nSignature Verified\n\nRegistration adds this release to Browse without installing it.","Register","set:catalog:registered:meilisearch=yes","Full-text search"),
 ("loki","3.4.2","approved","Log aggregation for Grafana\n\nPackage   lasso/loki\nVersion   3.4.2\nSource    community\nSignature Verified\n\nRegistration adds this release to Browse without installing it.","Register","set:catalog:registered:loki=yes","Log aggregation"),
 ("mailpit","1.23.1","approved","Local capture for development emails\n\nPackage   lasso/mailpit\nVersion   1.23.1\nSource    community\nSignature Verified\n\nRegistration adds this release to Browse without installing it.","Register","set:catalog:registered:mailpit=yes","Email testing"),
 ],
 BrowsePage::Sources => &[
 ("stable","Signed releases","enabled","Index   lab://stable/index.json\nTrust   Local signing key\n\nDisabling blocks installs, registrations and updates. Installed packages are retained.","Disable feed","set:catalog:feed:stable=disabled",""),
 ("community","Signed releases","enabled","Index   lab://community/index.json\nTrust   Local signing key\n\nDisabling blocks installs, registrations and updates. Installed packages are retained.","Disable feed","set:catalog:feed:community=disabled",""),
 ],
 BrowsePage::Network => &[
 ("Host traffic","7.9 MB/s","live","Host  local-dev\n11 services online\n395 requests/s through the gateway","Network chart","go:2:Network",""),
 ("edge","10.42.0.0/24","4/4 up","Bridge  edge\nSubnet  10.42.0.0/24\n\nMembers\ntraefik      healthy\nweb          healthy\napi          healthy\nauth         healthy","View topology","go:3:Network topology",""),
 ("backend","10.43.0.0/24","8/8 up","Bridge  backend\nSubnet  10.43.0.0/24\n\nMembers\napi          healthy\nworker       healthy\nauth         healthy\nscheduler    healthy\npostgres     healthy\nredis        degraded\nmongo        healthy\nnats         healthy","View topology","go:3:Network topology",""),
 ("observability","10.44.0.0/24","1/2 up","Bridge  observability\nSubnet  10.44.0.0/24\n\nMembers\ncollector    healthy\ngrafana      stopped","View topology","go:3:Network topology",""),
 ],
 BrowsePage::Routes => &[
 ("web.lasso.test","web:3000","healthy","GET https://web.lasso.test/\n\nGateway   traefik:443\nUpstream  web:3000\nHealth    healthy\nPolicy    TLS + forwarded headers","Open Endpoints","direct:inspect:web:Endpoints",""),
 ("api.lasso.test","api:8080","healthy","GET https://api.lasso.test/\n\nGateway   traefik:443\nUpstream  api:8080\nHealth    healthy\nPolicy    TLS + forwarded headers","Open Endpoints","direct:inspect:api:Endpoints",""),
 ("auth.lasso.test","auth:8443","healthy","GET https://auth.lasso.test/\n\nGateway   traefik:443\nUpstream  auth:8443\nHealth    healthy\nPolicy    TLS + forwarded headers","Open Endpoints","direct:inspect:auth:Endpoints",""),
 ("grafana.lasso.test","grafana:3001","stopped","GET https://grafana.lasso.test/\n\nGateway   traefik:443\nUpstream  grafana:3001\nHealth    stopped\nPolicy    TLS + forwarded headers","Open Endpoints","direct:inspect:grafana:Endpoints",""),
 ],
 BrowsePage::Ports => &[
 ("traefik",":443 / tcp","listening","Bind    127.0.0.1:443\nOwner   traefik\nVersion 3.3.4\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:traefik:Endpoints","Reverse proxy"),
 ("web",":3000 / tcp","listening","Bind    127.0.0.1:3000\nOwner   web\nVersion 2.8.1\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:web:Endpoints","Web dashboard"),
 ("api",":8080 / tcp","listening","Bind    127.0.0.1:8080\nOwner   api\nVersion 2.8.1\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:api:Endpoints","Application API"),
 ("worker",":8081 / tcp","listening","Bind    127.0.0.1:8081\nOwner   worker\nVersion 2.8.1\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:worker:Endpoints","Background jobs"),
 ("auth",":8443 / tcp","listening","Bind    127.0.0.1:8443\nOwner   auth\nVersion 26.1.2\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:auth:Endpoints","Identity & access"),
 ("scheduler",":9091 / tcp","listening","Bind    127.0.0.1:9091\nOwner   scheduler\nVersion 1.9.0\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:scheduler:Endpoints","Task scheduling"),
 ("postgres",":5432 / tcp","listening","Bind    127.0.0.1:5432\nOwner   postgres\nVersion 16.6\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:postgres:Endpoints","SQL database"),
 ("redis",":6379 / tcp","listening","Bind    127.0.0.1:6379\nOwner   redis\nVersion 7.4.2\nScope   loopback only\nStatus  degraded","Open Endpoints","direct:inspect:redis:Endpoints","In-memory cache"),
 ("mongo",":27017 / tcp","listening","Bind    127.0.0.1:27017\nOwner   mongo\nVersion 8.0.4\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:mongo:Endpoints","Document database"),
 ("nats",":4222 / tcp","listening","Bind    127.0.0.1:4222\nOwner   nats\nVersion 2.10.24\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:nats:Endpoints","Message broker"),
 ("collector",":4317 / tcp","listening","Bind    127.0.0.1:4317\nOwner   collector\nVersion 0.117.0\nScope   loopback only\nStatus  healthy","Open Endpoints","direct:inspect:collector:Endpoints","Telemetry pipeline"),
 ("grafana",":3001 / tcp","stopped","Bind    127.0.0.1:3001\nOwner   grafana\nVersion 11.4.0\nScope   loopback only\nStatus  stopped","Open Endpoints","direct:inspect:grafana:Endpoints","Monitoring dashboards"),
 ],
 BrowsePage::Storage => &[
 ("postgres-data","54.4 / 80 GiB","mounted","Owner  postgres\nMount  /var/lib/postgresql/data\nUsage  54.4 / 80 GiB\n\nLast snapshot\nYesterday 02:00","Snapshot","set:core:volume:postgres=12:00:00",""),
 ("mongo-data","23 / 50 GiB","mounted","Owner  mongo\nMount  /data/db\nUsage  23 / 50 GiB\n\nLast snapshot\nYesterday 02:00","Snapshot","set:core:volume:mongo=12:00:00",""),
 ("redis-data","410 / 1024 MiB","mounted","Owner  redis\nMount  /data\nUsage  410 / 1024 MiB\n\nLast snapshot\nYesterday 02:00","Snapshot","set:core:volume:redis=12:00:00",""),
 ("grafana-data","96 / 512 MiB","mounted","Owner  grafana\nMount  /var/lib/grafana\nUsage  96 / 512 MiB\n\nLast snapshot\nYesterday 02:00","Snapshot","set:core:volume:grafana=12:00:00",""),
 ("Disk usage","All volumes","summary","Review disk usage and remaining capacity across the stack.","View disk","go:2:Disk",""),
 ],
 BrowsePage::Certificates => &[
 ("*.lasso.test","8 days","expiring","Subject    *.lasso.test\nIssuer     Lasso Lab CA\nAlgorithm  ECDSA P-256\nValid for  8 days\n\nPrivate key remains hidden.","Renew for 90 days","set:core:cert:*.lasso.test=90 days",""),
 ("auth.lasso.test","47 days","valid","Subject    auth.lasso.test\nIssuer     Lasso Lab CA\nAlgorithm  ECDSA P-256\nValid for  47 days\n\nPrivate key remains hidden.","Renew for 90 days","set:core:cert:auth.lasso.test=90 days",""),
 ("collector.local","63 days","valid","Subject    collector.local\nIssuer     Lasso Lab CA\nAlgorithm  ECDSA P-256\nValid for  63 days\n\nPrivate key remains hidden.","Renew for 90 days","set:core:cert:collector.local=90 days",""),
 ],
 BrowsePage::Telemetry => &[
 ("OTLP receiver","gRPC :4317","healthy","Receiver  collector:4317\nCPU       0.8%\nMemory    106 MiB\n\nReceives traces from the local stack.","Open Logs","direct:inspect:collector:Logs",""),
 ("Host metrics","33.0% CPU","live","Resident memory  4058 MiB\nThroughput       7.9 MB/s\nSample window    15 min","Open dashboard","go:2:Overview",""),
 ("Trace export","OTLP / HTTP","on","Forward sampled spans to the simulated trace backend.\n\nCurrent setting  on → off","Disable","set:core:telemetry:export=off",""),
 ("Debug logging","Collector","off","Include verbose collector diagnostics in the simulated pipeline.\n\nCurrent setting  off → on","Enable","set:core:telemetry:debug=on",""),
 ],
 BrowsePage::Runtime => &[
 ("Core","local-dev","online","Local simulator\nTransport  in-memory\nRefresh  2 s","Instances","go:7:Instances",""),
 ("Service manager","11 online","1 degraded","Review running processes or request a coordinated restart.","Bulk operations","go:1:Bulk operations",""),
 ("Automatic startup","On launch","off","Review the startup policy and ordering for this runtime.","Startup policy","go:7:Automatic startup",""),
 ("Event buffer","600 entries","local","Logs and operation receipts live in memory until you quit.","Live logs","go:4:Live logs",""),
 ],
 BrowsePage::Instances => &[
 ("local-dev","127.0.0.1:17884","active","Profile    local-dev\nAddress    127.0.0.1:17884\nTransport  simulated\nScope      isolated lab","Open Stack","go:1:Services",""),
 ("staging","stage.lasso.test","available","Profile    staging\nAddress    stage.lasso.test\nTransport  simulated\nScope      isolated lab","Switch","env:staging",""),
 ("sandbox","lab.lasso.test","available","Profile    sandbox\nAddress    lab.lasso.test\nTransport  simulated\nScope      isolated lab","Switch","env:sandbox",""),
 ],
 BrowsePage::Security => &[
 ("Operator session","lab-operator","active","Role  operator\nAuthentication  simulated\nNo credentials are read or stored.","Access control","go:7:Access control",""),
 ("TLS inventory","3 certificates","expiring","Review certificate lifetime and request renewal.","Certificates","go:6:Certificates",""),
 ("Secret delivery","Broker","masked","Inspect leases without displaying credentials.","Secrets Broker","go:7:Secrets Broker",""),
 ("Audit trail","Local events","enabled","Review simulated operator decisions and receipts.","View audit","go:4:Audit",""),
 ],
 BrowsePage::Access => &[
 ("lab-observer","viewer","on","Read events and runtime state.\n\nCurrent setting  on → off","Disable","set:core:acl:lab-observer=off",""),
 ("ci-runner","automation","on","Run approved lifecycle actions.\n\nCurrent setting  on → off","Disable","set:core:acl:ci-runner=off",""),
 ("on-call","operator","on","View logs and manage service recovery.\n\nCurrent setting  on → off","Disable","set:core:acl:on-call=off",""),
 ("lab-operator","operator","current","The active operator cannot be disabled from this session.","Security","go:7:Security",""),
 ],
 BrowsePage::Broker => &[
 ("api","TTL 30 min","masked","Scope      services/api\nLease TTL  30 min\nDelivery   memory only\nValue      ••••••••","Renew lease","set:core:lease:api=60 min","Application API"),
 ("auth","TTL 30 min","masked","Scope      services/auth\nLease TTL  30 min\nDelivery   memory only\nValue      ••••••••","Renew lease","set:core:lease:auth=60 min","Identity & access"),
 ("postgres","TTL 30 min","masked","Scope      services/postgres\nLease TTL  30 min\nDelivery   memory only\nValue      ••••••••","Renew lease","set:core:lease:postgres=60 min","SQL database"),
 ("redis","TTL 30 min","masked","Scope      services/redis\nLease TTL  30 min\nDelivery   memory only\nValue      ••••••••","Renew lease","set:core:lease:redis=60 min","In-memory cache"),
 ("Service secrets","api","masked","Open bindings for the selected service.","View secrets","go:8:Secrets",""),
 ],
 BrowsePage::Mcp => &[
 ("Inventory","services.list","on","Allow read-only service discovery.\n\nCurrent setting  on → off","Disable","set:core:mcp:list=off",""),
 ("Diagnostics","logs.read","on","Allow reading recent redacted logs.\n\nCurrent setting  on → off","Disable","set:core:mcp:logs=off",""),
 ("Operations","service.restart","off","Expose restart previews. Confirmation remains required.\n\nCurrent setting  off → on","Enable","set:core:mcp:restart=on",""),
 ("Tool activity","Audit","local","Review recorded tool events.","Review audit","go:4:Audit",""),
 ],
 BrowsePage::Startup => &[
 ("Auto-start","Runtime","off","Start configured services at the next simulated launch. Running services are unchanged.\n\nCurrent setting  off → on","Enable","set:core:autostart=on",""),
 ("Startup order","Dependencies","ordered","Dependencies become ready before consumers start.","View order","go:3:Startup order",""),
 ("Manual controls","Stack","available","Start or stop eligible services.","Bulk operations","go:1:Bulk operations",""),
 ],
 BrowsePage::Diagnostics => &[
 ("Run checks","local-dev","1 warnings","Last run  Not run this session\n\nCheck reachability, health and log availability.","Run checks","direct:diagnostics",""),
 ("traefik",":443","healthy","Health probe  healthy\nCPU           4.0%\nMemory        88 MiB","Open Health","direct:inspect:traefik:Health","Reverse proxy"),
 ("web",":3000","healthy","Health probe  healthy\nCPU           1.9%\nMemory        154 MiB","Open Health","direct:inspect:web:Health","Web dashboard"),
 ("api",":8080","healthy","Health probe  healthy\nCPU           6.3%\nMemory        429 MiB","Open Health","direct:inspect:api:Health","Application API"),
 ("worker",":8081","healthy","Health probe  healthy\nCPU           4.0%\nMemory        285 MiB","Open Health","direct:inspect:worker:Health","Background jobs"),
 ("auth",":8443","healthy","Health probe  healthy\nCPU           4.1%\nMemory        731 MiB","Open Health","direct:inspect:auth:Health","Identity & access"),
 ("scheduler",":9091","healthy","Health probe  healthy\nCPU           0.6%\nMemory        75 MiB","Open Health","direct:inspect:scheduler:Health","Task scheduling"),
 ("postgres",":5432","healthy","Health probe  healthy\nCPU           4.5%\nMemory        1123 MiB","Open Health","direct:inspect:postgres:Health","SQL database"),
 ("redis",":6379","degraded","Health probe  degraded\nCPU           3.8%\nMemory        352 MiB","Open Health","direct:inspect:redis:Health","In-memory cache"),
 ("mongo",":27017","healthy","Health probe  healthy\nCPU           2.3%\nMemory        660 MiB","Open Health","direct:inspect:mongo:Health","Document database"),
 ("nats",":4222","healthy","Health probe  healthy\nCPU           0.7%\nMemory        55 MiB","Open Health","direct:inspect:nats:Health","Message broker"),
 ("collector",":4317","healthy","Health probe  healthy\nCPU           0.8%\nMemory        106 MiB","Open Health","direct:inspect:collector:Health","Telemetry pipeline"),
 ("grafana",":3001","stopped","Health probe  stopped\nCPU           0.0%\nMemory        0 MiB","Open Health","direct:inspect:grafana:Health","Monitoring dashboards"),
 ],
 };
 rows.iter().enumerate().map(|(i,(name,value,state,detail,action,command,purpose))|Record { id:format!("{page:?}-{i}"),service:demo_service(name,value),name:(*name).into(),state:(*state).into(),summary:detail.lines().next().unwrap_or("").into(),fields:vec![("value".into(),(*value).into()),("detail".into(),(*detail).into()),("action".into(),(*action).into()),("command".into(),(*command).into()),("purpose".into(),(*purpose).into()),("labDemo".into(),"yes".into())]}).collect()
}
#[rustfmt::skip]
pub(super) fn environment()->Env { let mut env=Env::default(); env.data.insert("env".into(),"local-dev".into());
env.services.push(Service{id:"traefik",status:"healthy",port:443,cpu:3.9899999999999998,mem:88,points:vec![1.981753040739514, 2.656138554300065, 2.516210965851658, 2.4336215563585326, 2.744448761596838, 2.2683486497594076, 1.2523232157035744, 1.2797172675667015, 2.023995825565035, 2.079340022195578, 1.9003827561549025, 2.2727797441918542, 2.2017125911526314, 2.8318670665415104, 1.16157018690721, 2.0465481537105523, 2.475612339178375, 2.3329278154489432, 2.657786093449779, 2.8568437811004697, 2.075601388059939, 1.5445117802983876, 2.1962705601732804, 2.737783725219382, 2.476822434857123, 2.475527942692127, 2.6822342579325986, 1.9834225759332027, 1.112459719251408, 1.4521345374743244, 2.159787572906513, 2.0526887741425206, 1.9417038137647322, 2.3018253217219122, 2.0014613119018576, 1.1569322870509116, 2.843160368329632, 2.2788672067375426, 2.512213330084079, 2.3689910360238464, 2.7332199841164124, 2.714818347337402, 1.8478727746063668, 1.6088318975397586, 2.4188201420219704, 2.7714090620377267, 2.432531819478031, 2.506839981247591, 2.560040102844727, 1.6985282388258134, 1.0620609622736426, 1.6643684527863065, 2.253707761353144, 2.0116806314776436, 1.9884520349465207, 2.282437263594595, 1.7775063752229359, 1.0715700845699996, 1.5647781685876156, 3.9899999999999998]});
env.services.push(Service{id:"web",status:"healthy",port:3000,cpu:1.9436920728566367,mem:154,points:vec![1.7778860191496744, 2.2161417657648173, 2.323047384776072, 1.575057359417657, 1.092812220679362, 1.4039446443050076, 1.5495340813246754, 1.3784076504588532, 1.6698727225323797, 1.9700964199130242, 1.416805150119985, 0.8083771054301654, 1.0765106766634034, 1.4740155987734544, 1.4299426507421047, 1.6827537073889378, 2.195775438564567, 1.9437071402320532, 1.269223740005906, 2.5067307402865087, 1.836596427227027, 1.8314256367811106, 1.8604068881160143, 2.2963445313501416, 2.175646143371255, 1.3592370437296264, 1.0896577976260589, 1.4919150836778468, 1.5456980138150456, 1.4150918343054073, 1.7702470046003715, 1.8922902592237243, 1.2024611832083079, 0.7745873897567133, 1.207847386082562, 1.5333874817163162, 1.4773493839370444, 1.8202562639085191, 2.2099750356730516, 1.7576492456928272, 1.1841780664836667, 1.4738534911261985, 3.0689573365788756, 1.8405548754907348, 1.9508758910397956, 2.328063807199361, 1.9810257479004942, 1.1798747363926416, 1.1399022202925027, 1.5750442371183901, 1.5344129973573064, 1.4681653691993537, 1.841631532262073, 1.7598948415835947, 1.0072118656021305, 0.8046776309430146, 1.349974580321954, 1.5777685364494851, 1.5386320646220888, 1.9436920728566367]});
env.services.push(Service{id:"api",status:"healthy",port:8080,cpu:6.270100978963911,mem:429,points:vec![11.164307590320835, 7.704526950511499, 13.558113597828823, 8.338949537942147, 7.018984159802122, 7.668419407620268, 10.655878729986862, 10.064199644972756, 6.198579568714653, 5.195738417139135, 6.451799887729263, 5.859066120431282, 6.066780634016141, 9.47225465963935, 10.79765988433147, 7.7650806302881055, 6.213711848351465, 7.882991706577574, 8.197102895930673, 7.853581573257858, 10.623623008278436, 12.839544676990892, 10.159781136026021, 7.149271397362348, 7.810327926390931, 14.126415751412164, 7.002359818574574, 8.397310887669873, 10.958144358080883, 9.132923121703131, 5.383060056736511, 5.319445410605481, 6.566962013695336, 5.86081047083133, 6.8170082601712965, 10.231182466191665, 10.316534521324288, 6.942252886883851, 6.317974583663614, 8.231634103285225, 8.216062863257529, 8.392682954978847, 11.477370875388731, 12.569889015393736, 9.088298107833399, 6.823455258311754, 8.030792619982472, 8.088136461675736, 13.049656504311002, 9.136224409919226, 10.931863924073655, 8.041770107024735, 4.7914150335929335, 5.596399789957586, 6.661715748256446, 5.992050006090774, 7.666949467358062, 10.723294915371806, 9.57688259048796, 6.270100978963911]});
env.services.push(Service{id:"worker",status:"healthy",port:8081,cpu:3.9754502086694994,mem:285,points:vec![5.308691466508111, 4.390360762366678, 3.8226282477624394, 5.560184198382139, 6.745792306506769, 5.278114484131335, 3.9577665545143392, 4.140482579071148, 6.909989007461903, 2.5685254578094834, 3.9088926830605843, 5.8168624465706555, 5.161508279309741, 3.7700094389499967, 4.075750124862382, 4.214876468952097, 3.396436951294038, 4.336970131220732, 6.668416167580139, 6.781316574097292, 5.160667114575404, 4.926123388263737, 5.18146534513059, 4.161960099520982, 4.122351718175466, 6.07499746989774, 6.606355489149808, 4.758722003960976, 3.781708664979607, 4.050146468139327, 3.2640540165761105, 6.115170494326275, 4.517756576631719, 5.956291164916806, 4.746142138322404, 3.5987849340454345, 4.147232027755786, 4.084909705686866, 3.491751449787083, 4.971726683786429, 7.030756687837771, 6.433070345869995, 4.83900363706684, 4.935440629700473, 5.026396454727508, 4.029426399744887, 4.54140370834447, 6.479051291728382, 6.284282006042379, 4.2542212521907805, 3.682337299817625, 3.9451633871883875, 3.066871857940036, 3.0459197252654886, 8.472447181773132, 5.903124521238221, 4.2966211175065245, 3.520341141458436, 4.22176125714561, 3.9754502086694994]});
env.services.push(Service{id:"auth",status:"healthy",port:8443,cpu:4.08025200811595,mem:731,points:vec![3.004699101955024, 4.4193206523518995, 4.36080189528287, 3.5446033731367006, 3.561693944290033, 3.2540597360713246, 2.012516261333791, 1.9340076561199944, 3.3261726492133508, 3.733220239434242, 2.9402048072915545, 2.8593473298803636, 3.004225124103252, 2.109461238732713, 4.095891181705731, 3.246312872810102, 4.308118497843044, 3.7957695140224104, 3.534130632241884, 3.8617169268824876, 3.2039347089025436, 2.4331405810284856, 3.3964339255150424, 4.625139479307662, 4.172228092903116, 3.4069088187720555, 3.489729056829593, 2.9563509777082544, 1.8283028819614406, 2.2314942284525774, 3.6307800251819344, 3.623973514702084, 2.785878224289836, 2.861730317271075, 2.8396434500329266, 1.9218195973795809, 2.062205357384172, 5.99799103336127, 4.354486874833113, 3.643466197007085, 3.5416749909611327, 3.767789502924238, 2.9547710783364005, 2.534222507115506, 3.809389328664631, 4.7159782529875045, 3.9309128066489096, 3.291292655175898, 3.3859303996127617, 2.6535827665949117, 1.7631232167248738, 2.600670273837636, 3.845281696557072, 3.438029166773479, 2.656359986874728, 2.8570224291215043, 2.6504954945411927, 1.8283796710397338, 2.436702139383241, 4.08025200811595]});
env.services.push(Service{id:"scheduler",status:"healthy",port:9091,cpu:0.6499648587278215,mem:75,points:vec![0.7320364339657656, 0.7627973408971815, 0.8047638219215384, 0.5766163511175592, 0.3700603319073949, 0.5138441471458116, 0.6847568688664865, 0.613221451039662, 0.5823686604137731, 0.6563764939976647, 0.5108915505535518, 0.2754616309193737, 0.37292822310733476, 0.6294358006546144, 0.6532432799968491, 0.6205944241208098, 0.7324231338651171, 0.6941272855396734, 0.4597601921320298, 0.46952023851553826, 1.1662316672690263, 0.8113166879824261, 0.7251137921484256, 0.7724593889834036, 0.7615450842275053, 0.5001393986384914, 0.3720410712812306, 0.5749608238995629, 0.6979182300741328, 0.5950449642301013, 0.5899145390398218, 0.634810154830223, 0.44014052741031817, 0.2627082397257315, 0.44427729094541424, 0.6750762841882368, 0.6488883608350913, 0.635012900746769, 0.7374735208022717, 0.6382881206756548, 0.4278610418720816, 0.5288944457586423, 0.7925034342164734, 1.2367717726822092, 0.7188839067559282, 0.7738217305897802, 0.7043789168245476, 0.43593284798908466, 0.39859983767319784, 0.6346954429459267, 0.6963400890265382, 0.5765361684449856, 0.5951640875658933, 0.5993681434199646, 0.37496653455252543, 0.2766941094603601, 0.5227398805525774, 0.7055128110856635, 0.6398285698855452, 0.6499648587278215]});
env.services.push(Service{id:"postgres",status:"healthy",port:5432,cpu:4.502158448720985,mem:1123,points:vec![8.564266866972227, 5.457160058227635, 5.10324565103641, 11.48255753566155, 6.82812230040183, 6.424780773462657, 7.8233671901135295, 7.622311291299515, 4.474423372977774, 3.1523242546810106, 5.002885860007825, 5.856884772728335, 5.521137774218048, 6.985739938221484, 8.062046424599677, 5.833715467864547, 4.028322568538171, 5.766467266559523, 7.473922216460796, 7.218597005123724, 8.084294044634891, 9.519611260816895, 7.754631272646822, 4.917087169792485, 5.449135279525761, 7.174460935258669, 11.3687750092374, 6.643428783282868, 7.961327476318786, 6.913724166115293, 3.725267267049654, 3.365226509326375, 5.5008882853275045, 5.942226170627749, 5.764815180394561, 7.392540702661768, 7.723586924792641, 5.106271862495758, 4.129261893867978, 6.414795852561237, 7.70354458747641, 7.353960127541306, 8.477592941577887, 9.330407579302625, 6.881062815075828, 4.612541504097521, 5.925380448759674, 7.3879217382521665, 6.686600525053733, 11.48692315534423, 7.910284747642731, 6.076129243002407, 3.1798758387191253, 3.7892489971414727, 5.954237883611421, 5.987558367724808, 6.054780208872511, 7.665442532542371, 7.197352084110952, 4.502158448720985]});
env.services.push(Service{id:"redis",status:"degraded",port:6379,cpu:3.7739310362002962,mem:352,points:vec![3.9012313725635073, 4.067029606230798, 3.6442546651168426, 4.528310013465934, 5.499221316211301, 4.280162767902201, 2.618740383321082, 2.773206277222575, 3.1840278563600877, 5.4727521787224775, 3.2946449421829795, 4.6818516902416905, 4.247694544498474, 2.6247618169842375, 2.6101002289059405, 3.508587606068361, 3.4480193305856823, 3.7857276462639935, 5.329418135583218, 5.56000806187545, 3.915956538966922, 3.270850458483408, 4.042117321502793, 4.027979653484715, 3.7759575315670286, 4.856520634358296, 5.3747678287304, 3.7356740871866414, 2.3989170521907788, 2.8996169899678192, 3.1800852246052864, 2.802247654424632, 6.399497283475781, 4.782253023981205, 3.8242203401755086, 2.366663905264566, 2.8023970430201977, 3.6518010879376996, 3.523827099914333, 4.153133279623411, 5.589550043273794, 5.228994015183845, 3.5194668637418802, 3.3382638902591912, 4.176767622696768, 3.9952182782836743, 3.9680548148245793, 5.115163137251146, 5.093953919778785, 3.1990997648409683, 2.3064385812208883, 3.0558614162255493, 3.169746515975361, 2.9349490869523254, 4.0159096187006496, 7.466890631716175, 3.358531993129551, 2.2328933626282503, 3.0577682815543206, 3.7739310362002962]});
env.services.push(Service{id:"mongo",status:"healthy",port:27017,cpu:2.3369499975728263,mem:660,points:vec![1.7798596244331149, 2.5791266237122503, 2.6302579873682608, 1.8868624163329832, 1.6182816820714034, 1.7051941513601045, 1.3417514673364073, 1.2234341064072884, 1.9325294431046756, 2.2733026267416636, 1.6466636635449792, 1.2498513370423563, 1.4596879117157975, 1.3527811312850657, 1.1943423904582136, 3.173542590738196, 2.5686524939817157, 2.2096291759078754, 1.6928480382858402, 1.856513952992593, 1.8918293146828526, 1.5965932166507197, 1.9776618064965648, 2.7071356864640874, 2.4746981711133023, 1.7102249835570769, 1.5945238686231638, 1.651442292157871, 1.2751383953720778, 1.361288565078631, 2.1101858118491394, 2.187184532011616, 1.4601363828248486, 1.2290772334214686, 1.4739589461017484, 1.314020116485505, 1.3195551046692182, 2.123026907410863, 3.885385654046705, 2.035944437146268, 1.6406790263559863, 1.8899846507342941, 1.8451195511094782, 1.6401634427114584, 2.1886972548363266, 2.7632846364122314, 2.2713170369265665, 1.5639841953570432, 1.5909458746575056, 1.592810015676121, 1.2485430435366562, 1.5355698565585356, 2.236163230460576, 2.038993825901327, 1.293881934210852, 1.2435105184393909, 1.4850634694403926, 1.3013180926017138, 1.492034287572321, 2.3369499975728263]});
env.services.push(Service{id:"nats",status:"healthy",port:4222,cpu:0.6509931379537421,mem:55,points:vec![0.9170601054142477, 0.7852784021539454, 0.8191403176935701, 0.6773896639399184, 0.46201399261281084, 0.6096839979757158, 0.8849224162027358, 0.8076545867471794, 0.6118771489639524, 0.6268069173720765, 0.5720290530279388, 0.36119605431943413, 0.44441591549418813, 0.7956675604769498, 0.8696558881323186, 0.7002955218142103, 0.7106200614696023, 0.7509092989847547, 0.5773930554730551, 0.565182151745354, 0.8948725553825708, 1.5588454255992183, 0.8663420984899829, 0.7685008879482829, 0.794056284032787, 0.6143205083178765, 0.46480751692232963, 0.6925359253067116, 0.9108411662377199, 0.7526626224379056, 0.58176254078654, 0.616276881190109, 0.5222146017147984, 0.3508042449100479, 0.5330943429164009, 0.8642646959646908, 0.8424878937790584, 0.6720137052761049, 0.7172794081020646, 0.7214419366327941, 0.5518772064968793, 0.6349130552462685, 0.9786222047223456, 1.0375107595674833, 1.3173042395384316, 0.75587992801763, 0.76116657347004, 0.560084339748721, 0.4940607156449177, 0.7747393404557193, 0.910226559619146, 0.6899964941940926, 0.5598908047034589, 0.6017293725500664, 0.4756165688763452, 0.36695237490390675, 0.6316938069733116, 0.908738542690878, 0.7998017989373697, 0.6509931379537421]});
env.services.push(Service{id:"collector",status:"healthy",port:4317,cpu:0.7917087212095808,mem:106,points:vec![1.3916383548930837, 0.92333561730614, 0.8172579894952429, 1.245048091192123, 2.188705558212322, 1.1766490911512568, 1.181643688770684, 1.1898982854320046, 0.7587780328432899, 0.4921324260539212, 0.8739949952742978, 1.2096282901176683, 1.0858371408731116, 1.0742685156904468, 1.228204202378673, 0.9808125086515366, 0.6618117457531617, 0.9694317235579434, 1.448314510447094, 1.4265758378180835, 1.3192260607228403, 1.453020659237514, 1.283529250650159, 0.834391574271622, 0.8966895613953775, 1.3466158041656138, 1.3747155272989249, 1.9320634845554603, 1.1784625371602864, 1.0998078140516752, 0.6419173343438936, 0.5378746135927199, 1.0072752563061287, 1.235993755765379, 1.0602210555104434, 1.0971570817448615, 1.1953771024545867, 0.8779184655954273, 0.682118875999128, 1.1202020305312723, 1.5175175658294349, 1.3969128319496826, 1.3233349165351334, 1.4325494230784837, 1.1649059430078397, 0.7847147095168127, 1.0061918934637837, 1.4245599907113955, 1.3291739187168192, 1.1072263199685786, 1.9550400910807764, 0.9928771235350181, 0.5562637123905145, 0.6265430991603225, 1.1303520279244452, 1.233414870397626, 1.035394302851985, 1.1160743473554706, 1.1412649979602085, 0.7917087212095808]});
env.services.push(Service{id:"grafana",status:"stopped",port:3001,cpu:0.0,mem:0,points:vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]});
env.history.push(Sample{cpu:40.52342997691511,net:7.182562319445963,req:345.0});
env.history.push(Sample{cpu:35.9612163338229,net:7.72106919201175,req:381.0});
env.history.push(Sample{cpu:40.39972252413372,net:8.06159334057921,req:394.0});
env.history.push(Sample{cpu:41.84920009694724,net:7.952380802326733,req:386.0});
env.history.push(Sample{cpu:38.13013657429219,net:8.151123277783013,req:402.0});
env.history.push(Sample{cpu:34.58320185088509,net:8.67799684442124,req:436.0});
env.history.push(Sample{cpu:33.96320085747417,net:8.267116820579378,req:414.0});
env.history.push(Sample{cpu:33.026540796337684,net:6.5166369791121035,req:318.0});
env.history.push(Sample{cpu:31.67261428815088,net:4.91814274291562,req:231.0});
env.history.push(Sample{cpu:28.220615454060276,net:4.871294770897446,req:233.0});
env.history.push(Sample{cpu:28.519195348947864,net:5.940460688374748,req:292.0});
env.history.push(Sample{cpu:31.25130652187318,net:6.5460313565249555,req:322.0});
env.history.push(Sample{cpu:30.642438815152115,net:6.22541853156365,req:305.0});
env.history.push(Sample{cpu:33.120262765949825,net:6.140886306382795,req:297.0});
env.history.push(Sample{cpu:36.17840644302057,net:6.538281754632494,req:315.0});
env.history.push(Sample{cpu:33.773119952407455,net:6.408554878857779,req:311.0});
env.history.push(Sample{cpu:30.739504409424946,net:5.579748105826198,req:269.0});
env.history.push(Sample{cpu:34.46865870431547,net:5.453247808903571,req:257.0});
env.history.push(Sample{cpu:39.30831567759041,net:6.883399576262169,req:330.0});
env.history.push(Sample{cpu:40.956586843695355,net:8.794958084248687,req:434.0});
env.history.push(Sample{cpu:40.172832828702454,net:9.40614798788886,req:469.0});
env.history.push(Sample{cpu:41.78498377213279,net:8.652839610531187,req:425.0});
env.history.push(Sample{cpu:39.443753396895694,net:7.768650081525496,req:379.0});
env.history.push(Sample{cpu:34.99805359370511,net:7.625953286248922,req:377.0});
env.history.push(Sample{cpu:34.909458227559654,net:7.623826997461431,req:377.0});
env.history.push(Sample{cpu:43.64536929079974,net:7.329488862979193,req:349.0});
env.history.push(Sample{cpu:41.41996724220608,net:7.0240792138129455,req:335.0});
env.history.push(Sample{cpu:34.817826925339276,net:7.549627846208142,req:373.0});
env.history.push(Sample{cpu:33.64891849544217,net:8.259574043890611,req:414.0});
env.history.push(Sample{cpu:31.903935311956193,net:7.551694447486948,req:377.0});
env.history.push(Sample{cpu:27.03706139367577,net:5.598889473448217,req:275.0});
env.history.push(Sample{cpu:29.147188798375765,net:4.461532531161018,req:209.0});
env.history.push(Sample{cpu:32.34491414864931,net:4.880277939567583,req:228.0});
env.history.push(Sample{cpu:31.558307332929417,net:5.743399375990306,req:277.0});
env.history.push(Sample{cpu:30.71268970255512,net:6.047104552861322,req:295.0});
env.history.push(Sample{cpu:32.15182955269354,net:6.207643909264645,req:302.0});
env.history.push(Sample{cpu:35.378774088281716,net:6.933090578118761,req:338.0});
env.history.push(Sample{cpu:34.19032202604067,net:7.552567728624975,req:374.0});
env.history.push(Sample{cpu:32.56174772677342,net:7.117481945442561,req:352.0});
env.history.push(Sample{cpu:36.05727292296606,net:6.157374550151185,req:294.0});
env.history.push(Sample{cpu:40.13692206396111,net:6.183286129535066,req:290.0});
env.history.push(Sample{cpu:39.81587376865072,net:7.633580970447618,req:371.0});
env.history.push(Sample{cpu:41.124615613880415,net:9.17699077473313,req:455.0});
env.history.push(Sample{cpu:41.504605792841666,net:9.348110539028198,req:464.0});
env.history.push(Sample{cpu:38.741401706198424,net:8.525793640948761,req:422.0});
env.history.push(Sample{cpu:34.35379356719888,net:7.934491045612773,req:395.0});
env.history.push(Sample{cpu:35.55315638662358,net:7.783275753278966,req:385.0});
env.history.push(Sample{cpu:38.032841375529806,net:7.122788193012715,req:345.0});
env.history.push(Sample{cpu:42.013146024628334,net:6.192315504591079,req:288.0});
env.history.push(Sample{cpu:38.11309494388067,net:6.008714278653136,req:283.0});
env.history.push(Sample{cpu:34.000671512373835,net:7.008016116296972,req:344.0});
env.history.push(Sample{cpu:30.647107891997003,net:7.665530589407927,req:385.0});
env.history.push(Sample{cpu:26.096012071520192,net:6.728304289716484,req:339.0});
env.history.push(Sample{cpu:26.442756680183273,net:5.206626160324399,req:254.0});
env.history.push(Sample{cpu:34.0311513853292,net:4.776747633247901,req:220.0});
env.history.push(Sample{cpu:34.41433272363038,net:5.289943985367128,req:248.0});
env.history.push(Sample{cpu:30.829750696770994,net:5.725914016722504,req:277.0});
env.history.push(Sample{cpu:32.65133403779381,net:5.967632016907051,req:288.0});
env.history.push(Sample{cpu:33.666806240247226,net:6.640003349765934,req:324.0});
env.history.push(Sample{cpu:32.965201468991246,net:7.9011648352557895,req:395.0});
env.logs.push(Log{time:"11:40:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:40:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:40:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:40:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:40:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:40:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:40:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:40:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:40:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:40:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:40:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:40:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:40:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:40:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:40:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:40:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:40:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:41:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:41:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:41:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:41:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:41:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:41:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:41:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:41:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:41:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:41:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:41:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:41:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:41:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:41:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:41:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:41:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:41:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:41:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:41:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:41:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:41:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:41:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:41:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:41:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:41:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:41:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:41:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:41:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:41:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:41:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:42:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:42:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:42:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:42:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:42:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:42:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:42:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:42:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:42:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:42:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:42:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:42:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:42:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:42:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:42:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:42:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:42:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:42:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:42:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:42:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:42:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:42:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:42:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:42:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:42:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:42:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:42:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:42:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:42:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:42:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:43:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:43:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:43:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:43:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:43:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:43:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:43:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:43:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:43:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:43:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:43:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:43:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:43:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:43:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:43:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:43:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:43:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:43:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:43:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:43:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:43:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:43:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:43:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:43:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:43:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:43:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:43:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:43:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:43:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:43:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:44:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:44:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:44:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:44:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:44:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:44:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:44:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:44:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:44:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:44:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:44:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:44:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:44:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:44:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:44:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:44:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:44:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:44:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:44:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:44:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:44:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:44:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:44:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:44:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:44:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:44:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:44:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:44:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:44:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:44:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:45:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:45:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:45:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:45:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:45:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:45:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:45:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:45:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:45:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:45:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:45:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:45:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:45:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:45:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:45:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:45:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:45:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:45:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:45:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:45:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:45:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:45:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:45:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:45:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:45:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:45:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:45:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:45:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:45:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:45:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:46:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:46:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:46:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:46:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:46:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:46:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:46:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:46:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:46:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:46:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:46:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:46:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:46:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:46:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:46:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:46:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:46:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:46:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:46:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:46:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:46:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:46:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:46:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:46:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:46:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:46:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:46:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:46:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:46:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:46:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:47:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:47:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:47:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:47:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:47:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:47:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:47:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:47:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:47:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:47:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:47:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:47:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:47:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:47:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:47:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:47:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:47:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:47:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:47:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:47:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:47:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:47:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:47:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:47:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:47:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:47:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:47:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:47:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:47:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:47:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:48:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:48:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:48:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:48:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:48:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:48:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:48:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:48:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:48:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:48:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:48:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:48:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:48:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:48:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:48:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:48:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:48:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:48:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:48:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:48:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:48:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:48:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:48:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:48:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:48:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:48:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:48:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:48:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:48:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:48:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:49:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:49:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:49:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:49:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:49:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:49:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:49:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:49:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:49:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:49:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:49:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:49:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:49:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:49:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:49:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:49:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:49:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:49:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:49:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:49:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:49:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:49:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:49:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:49:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:49:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:49:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:49:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:49:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:49:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:49:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:50:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:50:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:50:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:50:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:50:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:50:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:50:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:50:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:50:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:50:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:50:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:50:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:50:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:50:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:50:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:50:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:50:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:50:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:50:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:50:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:50:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:50:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:50:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:50:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:50:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:50:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:50:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:50:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:50:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:50:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:51:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:51:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:51:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:51:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:51:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:51:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:51:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:51:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:51:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:51:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:51:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:51:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:51:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:51:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:51:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:51:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:51:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:51:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:51:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:51:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:51:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:51:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:51:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:51:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:51:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:51:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:51:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:51:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:51:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:51:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:52:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:52:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:52:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:52:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:52:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:52:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:52:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:52:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:52:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:52:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:52:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:52:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:52:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:52:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:52:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:52:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:52:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:52:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:52:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:52:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:52:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:52:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:52:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:52:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:52:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:52:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:52:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:52:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:52:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:52:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:53:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:53:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:53:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:53:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:53:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:53:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:53:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:53:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:53:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:53:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:53:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:53:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:53:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:53:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:53:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:53:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:53:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:53:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:53:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:53:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:53:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:53:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:53:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:53:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:53:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:53:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:53:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:53:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:53:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:53:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:54:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:54:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:54:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:54:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:54:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:54:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:54:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:54:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:54:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:54:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:54:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:54:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:54:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:54:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:54:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:54:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:54:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:54:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:54:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:54:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:54:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:54:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:54:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:54:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:54:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:54:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:54:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:54:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:54:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:54:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:55:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:55:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:55:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:55:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:55:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:55:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:55:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:55:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:55:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:55:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:55:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:55:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:55:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:55:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:55:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:55:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:55:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:55:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:55:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:55:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:55:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:55:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:55:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:55:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:55:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:55:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:55:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:55:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:55:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:55:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:56:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:56:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:56:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:56:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:56:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:56:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:56:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:56:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:56:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:56:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:56:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:56:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:56:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:56:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:56:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:56:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:56:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:56:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:56:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:56:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:56:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:56:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:56:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:56:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:56:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:56:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:56:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:56:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:56:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:56:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:57:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:57:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:57:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:57:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:57:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:57:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:57:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:57:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:57:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:57:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:57:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:57:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:57:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:57:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:57:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:57:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:57:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:57:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:57:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:57:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:57:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:57:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:57:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:57:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:57:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:57:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:57:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:57:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:57:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:57:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:58:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:58:02".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:58:04".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:58:06".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:58:08".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:58:10".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:58:12".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:58:14".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:58:16".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:58:18".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:58:20".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:58:22".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:58:24".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:58:26".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:58:28".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:58:30".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:58:32".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:58:34".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:58:36".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:58:38".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:58:40".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:58:42".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:58:44".into(),id:"traefik".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:44".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:58:46".into(),id:"web".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:46".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:58:48".into(),id:"api".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:48".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:58:50".into(),id:"worker".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:50".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:58:52".into(),id:"auth".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:52".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:58:54".into(),id:"scheduler".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:54".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:58:56".into(),id:"postgres".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:58:56".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:58:58".into(),id:"redis".into(),level:"INFO".into(),text:"High latency · 86 ms".into()});
env.logs.push(Log{time:"11:58:58".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:59:00".into(),id:"mongo".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:59:00".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:59:02".into(),id:"nats".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:59:02".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:59:04".into(),id:"collector".into(),level:"INFO".into(),text:"Health check passed".into()});
env.logs.push(Log{time:"11:59:04".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:59:06".into(),id:"grafana".into(),level:"INFO".into(),text:"Stopped by operator".into()});
env.logs.push(Log{time:"11:59:06".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:59:08".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:59:10".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:59:12".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:59:14".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:59:16".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:59:18".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:59:20".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:59:22".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:59:24".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:59:26".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:59:28".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:59:30".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:59:32".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:59:34".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"11:59:36".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env.logs.push(Log{time:"11:59:38".into(),id:"mongo".into(),level:"INFO".into(),text:"WiredTiger checkpoint completed".into()});
env.logs.push(Log{time:"11:59:40".into(),id:"nats".into(),level:"INFO".into(),text:"Delivered 64 messages · queue drained".into()});
env.logs.push(Log{time:"11:59:42".into(),id:"collector".into(),level:"INFO".into(),text:"Exported 128 spans to local sink".into()});
env.logs.push(Log{time:"11:59:44".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:59:46".into(),id:"traefik".into(),level:"INFO".into(),text:"GET /health  200 OK  4 ms".into()});
env.logs.push(Log{time:"11:59:48".into(),id:"web".into(),level:"INFO".into(),text:"GET /dashboard  200 OK  18 ms".into()});
env.logs.push(Log{time:"11:59:50".into(),id:"api".into(),level:"INFO".into(),text:"GET /v1/services  200 OK  14 ms".into()});
env.logs.push(Log{time:"11:59:52".into(),id:"worker".into(),level:"INFO".into(),text:"Job sync_catalog completed in 241 ms".into()});
env.logs.push(Log{time:"11:59:54".into(),id:"auth".into(),level:"INFO".into(),text:"Session validated · realm local".into()});
env.logs.push(Log{time:"11:59:56".into(),id:"scheduler".into(),level:"INFO".into(),text:"Next run scheduled in 60 s".into()});
env.logs.push(Log{time:"11:59:58".into(),id:"postgres".into(),level:"INFO".into(),text:"Checkpoint complete · 148 buffers written".into()});
env.logs.push(Log{time:"12:00:00".into(),id:"redis".into(),level:"WARN".into(),text:"Slow command · GET session:* took 86 ms".into()});
env }

fn demo_service(name: &str, value: &str) -> Option<String> {
    [
        "traefik",
        "web",
        "api",
        "worker",
        "auth",
        "scheduler",
        "postgres",
        "redis",
        "mongo",
        "nats",
        "collector",
        "grafana",
    ]
    .into_iter()
    .find(|id| {
        name == *id
            || name.strip_suffix(id).is_some_and(|p| p.ends_with(' '))
            || value == *id
            || value.strip_prefix(id).is_some_and(|p| p.starts_with(':'))
    })
    .map(str::to_string)
}
