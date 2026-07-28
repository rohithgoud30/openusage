# Proxy Support

Proxy configuration is not implemented in this Linux fork. The old
`~/.openusage/config.json` proxy format is not read.

`HTTP_PROXY` and `HTTPS_PROXY` support is a planned follow-up in the Swift HTTP client. Until that
work lands, provider and pricing requests use the direct system connection.

See [Limitations compared with macOS](linux-port.md#limitations-compared-with-macos) for the current
port status.
