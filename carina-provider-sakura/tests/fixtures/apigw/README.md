# Test certificates

Self-signed certificates for `api.example.com` and their keys, used only
by the API Gateway tests against sakumock (which checks that a
certificate parses and matches its key). They protect nothing.

Regenerate with:

```bash
openssl req -x509 -newkey rsa:2048 -nodes -keyout rsa.key -out rsa.crt \
  -days 36500 -subj "/CN=api.example.com"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -keyout ec.key -out ec.crt -days 36500 -subj "/CN=api.example.com"
```
