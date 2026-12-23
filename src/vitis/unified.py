# unified.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Run with Vitis Unified's own interpreter, not system Python."""

import os
from pathlib import Path

import vitis


def record(name, value):
    Path(name).write_text(value + "\n", encoding="utf-8")


def configure_bsp(domain, settings):
    # On PS7 the standalone generator can use stdin for BOTH addresses
    # even when the API reports a different stdout. Never change an omitted
    # stream to compensate. Compare against its actual default instead.
    if "stdin" in settings or "stdout" in settings:
        streams = []
        for key in ("stdin", "stdout"):
            if key in settings:
                streams.append(settings[key])
            else:
                streams.append(domain.get_config("os", "standalone_" + key)["value"])
        if streams[0] != streams[1]:
            raise ValueError("Unified Vitis requires matching bsp.stdin and bsp.stdout; "
                             "set both explicitly to change the console")

    for key, value in settings.items():
        # The standalone_sleep_timer parameter is deprecated. The active
        # implementation is a setting of the xiltimer library.
        if key == "sleep_timer":
            group, param, library = "lib", "XILTIMER_sleep_timer", "xiltimer"
        else:
            group, param, library = "os", "standalone_" + key, None
        options = domain.get_config(group, param, library)["possible_options"]
        if value not in options:
            raise ValueError(f"bsp.{key}: '{value}' not available; choices: {options}")
        print(f"SHIRAN: bsp.{key} = {value}")
        domain.set_config(group, param, value, library)
        yield key, group, param, library, value


def run(client):
    client.set_workspace(str(Path("ws").resolve()))
    xsa = str(Path("design.xsa").resolve())
    options = client.get_processor_os_list(xsa=xsa)
    # Linux can report a whole CPU cluster. Only individual standalone
    # instances are usable for this domain.
    names = [cpu for item in options.os_processors
             if item.os == "standalone" for cpu in item.cpuInstance]
    record("processors.txt", "\n".join(names))

    domain = os.environ.get("SHIRAN_DOMAIN")
    if not domain:
        return "processors"
    cpu = os.environ["SHIRAN_PROCESSOR"]
    if cpu not in names:
        raise RuntimeError(f"Processor '{cpu}' not found")

    platform = client.create_platform_component(
        name="board", hw_design=xsa, domain_name=domain, cpu=cpu, os="standalone"
    )
    checks = []
    if Path("bsp.txt").exists():
        lines = Path("bsp.txt").read_text(encoding="ascii").splitlines()
        settings = {key: "None" if value == "none" else value
                    for key, value in (line.split() for line in lines)}
        selected = platform.get_domain(domain)
        checks = list(configure_bsp(selected, settings))
    if platform.build() != 0:
        raise RuntimeError("Vitis platform build failed")
    for key, group, param, library, value in checks:
        actual = selected.get_config(group, param, library)["value"]
        if actual != value:
            raise RuntimeError(f"bsp.{key}: requested '{value}', Vitis reports '{actual}'")
    if os.environ["SHIRAN_LINKER"] == "1":
        # Component creation generates src/lscript.ld for the selected domain.
        # Do not import sources or build the disposable application.
        xpfm = Path("ws/board/export/board/board.xpfm").resolve()
        client.create_app_component(
            name="layout", platform=str(xpfm), domain=domain, template="empty_application"
        )
    return "platform"


release = os.environ["RDI_INSTALLVERSION"]
record("release.txt", release)
if ".".join(release.split(".")[:2]) != os.environ["SHIRAN_EXPECTED_VITIS"]:
    raise RuntimeError(f"Unexpected Unified Vitis release: {release}")
try:
    result = run(vitis.create_client())
finally:
    vitis.dispose()
record("complete.txt", result)
