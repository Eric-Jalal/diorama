#!/usr/bin/env python3
"""Docker as a Diorama source.

    diorama --feed "python3 examples/docker/feed.py"

One host, its compose projects, their containers, and the networks they share.
It shows the whole of what a source is: write changes as lines of JSON on stdout,
read questions as lines of JSON on stdin, stop when either closes.
"""
import json
import os
import re
import subprocess
import sys
import threading
import time

HOST = "docker/local"


def say(line):
    try:
        print(json.dumps(line), flush=True)
    except BrokenPipeError:
        os._exit(0)


def docker(*words):
    done = subprocess.run(["docker", *words], capture_output=True, text=True)
    return done.stdout if done.returncode == 0 else ""


def rows(*words):
    return [json.loads(line) for line in docker(*words, "--format", "{{json .}}").splitlines() if line.strip()]


def health(row):
    state, status = row.get("State", ""), row.get("Status", "")
    if state == "running":
        if "unhealthy" in status:
            return "warn"
        return "progressing" if "starting" in status else "ok"
    if state == "restarting":
        return "progressing"
    if state == "exited":
        code = re.search(r"Exited \((\d+)\)", status)
        return "done" if code and code.group(1) == "0" else "error"
    return "unknown"


def world():
    used = {row["Name"]: row for row in rows("stats", "--no-stream")}
    wanted, links = {}, set()
    wanted[HOST] = {"kind": "docker-host", "name": "docker", "status": "ok"}
    for row in rows("ps", "--all"):
        labels = dict(pair.split("=", 1) for pair in row.get("Labels", "").split(",") if "=" in pair)
        project = labels.get("com.docker.compose.project", "standalone")
        home = f"{HOST}/{project}"
        wanted[home] = {"kind": "docker-project", "name": project, "parent": HOST}
        key = f"{home}/{row['Names']}"
        entity = {
            "kind": "docker-container",
            "name": row["Names"],
            "parent": home,
            "status": health(row),
            "attrs": {"image": row.get("Image", ""), "state": row.get("Status", ""), "ports": row.get("Ports", "")},
        }
        usage = used.get(row["Names"])
        if usage:
            entity["load"] = min(float(usage["CPUPerc"].rstrip("%") or 0) / 100.0, 1.0)
            entity["attrs"]["usage"] = f"cpu {usage['CPUPerc']} · memory {usage['MemUsage']}"
        entity["attrs"] = {name: value for name, value in entity["attrs"].items() if value}
        wanted[key] = entity
        for network in filter(None, row.get("Networks", "").split(",")):
            wanted[f"{HOST}/net/{network}"] = {"kind": "docker-network", "name": network, "parent": HOST}
            links.add((key, f"{HOST}/net/{network}"))
    return wanted, links


def answer():
    for line in sys.stdin:
        asked = json.loads(line)
        key = asked.get("key", "")
        if asked.get("ask") != "detail" or not key.startswith(HOST + "/") or "/net/" in key or key.count("/") != 3:
            continue
        name = key.rsplit("/", 1)[1]
        done = subprocess.run(["docker", "logs", "--tail", "40", name], capture_output=True, text=True)
        log = (done.stdout + done.stderr).strip() or "(nothing written)"
        say({"event": "detail", "key": key, "detail": {"sections": [{"section": "text", "title": "Log", "body": log}]}})
    os._exit(0)


def main():
    say({"op": "clear", "prefix": HOST})
    say({"op": "kind", "name": "docker-host", "size": [8, 0.4, 8], "color": [0.13, 0.17, 0.24], "open_at": 0.02})
    say({"op": "kind", "name": "docker-project", "size": [3, 0.3, 3], "color": [0.2, 0.25, 0.33], "open_at": 0.04})
    say({"op": "kind", "name": "docker-container", "size": [1.4, 1.2, 1.4], "group_by": "image"})
    say({"op": "kind", "name": "docker-network", "shape": "cylinder", "size": [1.8, 0.5, 1.8], "plane": 1, "color": [0.2, 0.55, 0.65]})
    threading.Thread(target=answer, daemon=True).start()
    shown, linked = {}, set()
    while True:
        wanted, links = world()
        for key in shown.keys() - wanted.keys():
            say({"op": "remove", "key": key})
        for key, entity in wanted.items():
            if shown.get(key) != entity:
                say({"op": "put", "key": key, **entity})
        for start, end in linked - links:
            say({"op": "unlink", "from": start, "to": end, "kind": "attached"})
        for start, end in links - linked:
            say({"op": "link", "from": start, "to": end, "kind": "attached"})
        shown, linked = wanted, links
        time.sleep(3)


if __name__ == "__main__":
    main()
