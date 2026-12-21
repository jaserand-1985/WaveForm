"""Compare the shader text each engine gives the graphics card, and the uniforms the driver keeps of it.

Compiles every scene in both engines, so it needs a graphics card with OpenGL 3.3.
"""
import json
import subprocess
import sys
from pathlib import Path

import moderngl

REPO = Path(__file__).resolve().parents[2]
DRIVER = REPO / "engine" / "target" / "debug" / "examples" / "shaders.exe"
sys.path.insert(0, str(REPO))
from stviz import gl  # noqa: E402


def python_programs() -> dict:
    made, compile_program = [], moderngl.Context.program

    def keep(self, **kw):
        program = compile_program(self, **kw)
        made.append((kw["vertex_shader"], kw["fragment_shader"], program))
        return program

    moderngl.Context.program = keep
    try:
        engine = gl.Engine(64, 36, 1)
        names = ["down", "up", "composite"]
        for path in sorted((REPO / "shaders" / "scenes").glob("*.glsl")):
            engine.load(path.stem)
            names.append(path.stem)
        out = {}
        for name, (vertex, fragment, program) in zip(names, made, strict=True):
            uniforms = {k: m.array_length for k in program if isinstance(m := program[k], moderngl.Uniform)}
            out[name] = {"vertex": vertex, "fragment": fragment, "uniforms": uniforms}
        engine.close()
        return out
    finally:
        moderngl.Context.program = compile_program


def main() -> None:
    assert DRIVER.is_file(), f"Build the example first: {DRIVER}"
    rust = subprocess.Popen([str(DRIVER), str(REPO)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    want = python_programs()
    out, err = rust.communicate(timeout=300)
    assert rust.returncode == 0, err.decode("utf-8", "replace")
    got = {row.pop("name"): row for row in map(json.loads, out.decode("utf-8").splitlines())}
    assert got.keys() == want.keys(), got.keys() ^ want.keys()
    for name, reference in want.items():
        for part in ("vertex", "fragment", "uniforms"):
            assert got[name][part] == reference[part], f"{name}: the {part} differs"
    kept = sum(len(r["uniforms"]) for r in got.values())
    print(err.decode("utf-8", "replace").strip())
    print(f"SHADER PARITY PASSED ({len(got) - 3} scenes, 3 passes, {kept} uniforms)")


if __name__ == "__main__":
    main()
