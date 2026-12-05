#!/usr/bin/env python3
"""Minimal stdlib client for the windows-lab MCP server (docs/lab/windows-lab.md).

For agents whose session did not load the server natively. Reads the bearer token from
WINLAB_MCP_TOKEN or, if unset, fetches the current one over `ssh winlab`; never prints it.

    mcp_call.py tools                         # list tools with their input schemas
    mcp_call.py call <tool> '<json-arguments>'  # call one tool, print its text content
"""
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

URL = os.environ.get("WINLAB_MCP_URL", "http://127.0.0.1:8000/mcp")


def token_over_ssh() -> str:
    """Current token straight from the lab over verified SSH (survives rotation); never printed."""
    cmd = ('((Get-Content -LiteralPath C:\\AgentLab\\Config\\windows-mcp.toml | '
           'Select-String "^auth_key =").Line.Split([char]34))[1]')
    try:
        out = subprocess.run(["ssh", "-o", "BatchMode=yes", "winlab", cmd], capture_output=True,
                             text=True, timeout=30, check=False).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return out.strip()


def main() -> int:
    token = os.environ.get("WINLAB_MCP_TOKEN", "").strip() or token_over_ssh()
    if not token or len(sys.argv) < 2:
        sys.stderr.write(__doc__ or "")
        return 2
    headers = {
        "Accept": "application/json, text/event-stream",
        "Content-Type": "application/json",
        "Authorization": f"Bearer {token}",
    }

    def rpc(payload, method="POST"):
        body = json.dumps(payload).encode() if payload is not None else None
        req = urllib.request.Request(URL, data=body, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=300) as resp:
                sid = resp.headers.get("Mcp-Session-Id")
                if "id" not in (payload or {}):
                    return sid, None
                if "text/event-stream" in resp.headers.get("Content-Type", ""):
                    for line in resp:
                        if line.startswith(b"data: "):
                            reply = json.loads(line[6:])
                            if reply.get("id") == payload["id"]:
                                return sid, reply
                    raise RuntimeError("no matching response in stream")
                return sid, json.loads(resp.read())
        except urllib.error.HTTPError as err:  # never echo request headers
            raise RuntimeError(f"HTTP {err.code}") from None

    init = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "hostspd-mcp-call", "version": "0.1"}}}
    sid, reply = rpc(init)
    if sid:
        headers["Mcp-Session-Id"] = sid
    headers["MCP-Protocol-Version"] = reply["result"]["protocolVersion"]
    rpc({"jsonrpc": "2.0", "method": "notifications/initialized"})
    try:
        if sys.argv[1] == "tools":
            _, reply = rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
            for tool in reply["result"]["tools"]:
                print(json.dumps({"name": tool["name"], "description": tool.get("description", ""),
                                  "input": tool.get("inputSchema", {}).get("properties", {})}))
            return 0
        if sys.argv[1] == "call" and len(sys.argv) >= 3:
            args = json.loads(sys.argv[3]) if len(sys.argv) > 3 else {}
            _, reply = rpc({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                            "params": {"name": sys.argv[2], "arguments": args}})
            if "error" in reply:
                print(json.dumps(reply["error"]))
                return 1
            result = reply["result"]
            for item in result.get("content", []):
                print(item["text"] if item.get("type") == "text" else f"<{item.get('type')} content>")
            return 1 if result.get("isError") else 0
        sys.stderr.write(__doc__ or "")
        return 2
    finally:
        if sid:
            try:
                rpc(None, method="DELETE")
            except RuntimeError:
                pass


if __name__ == "__main__":
    sys.exit(main())
