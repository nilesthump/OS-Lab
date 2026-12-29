"""Build a self-contained OS-Lab Pages site. Only _site is deployed."""
from hashlib import sha256
from html import escape
import json
from pathlib import Path
import shutil
from string import Template

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "_site"
PROJECTS = ("ElevatorSchedule", "TrafficSim")  # First project also serves the home page.


def read_project(slug):
    data = json.loads((ROOT / slug / "project.json").read_text(encoding="utf-8"))
    times = [row[0] for row in data["chapters"]]
    if not times or times[0] != 0 or times != sorted(set(times)) or times[-1] >= data["duration"]:
        raise ValueError(f"{slug}: chapters must start at zero and increase within the video")
    return data


def timestamp(seconds):
    minutes, rest = divmod(round(seconds), 60)
    return f"{minutes:02}:{rest:02}"


def versioned(filename):
    data = (ROOT / "shared" / filename).read_bytes()
    return f"shared/{filename}?v={sha256(data).hexdigest()[:10]}"


def render(slug, prefix):
    project = projects[slug]
    navigation = []
    for key, info in projects.items():
        current = ' aria-current="page"' if key == slug else ""
        navigation.append(
            f'<a href="{prefix}{key}/"{current}><svg aria-hidden="true">'
            f'<use href="#{key}"/></svg>{escape(info["name"])}'
            '<svg class="chevron" aria-hidden="true"><use href="#right"/></svg></a>'
        )
    chapters = []
    for time, label, note in project["chapters"]:
        chapters.append(
            f'<li><button type="button" data-time="{time}" data-note="{escape(note)}">'
            f'<span>{escape(label)}</span><small>{timestamp(time)}</small></button></li>'
        )
    return template.substitute(
        css=versioned("site.css"), script=versioned("player.js"),
        root=prefix, slug=slug, directory=f"{prefix}{slug}/",
        nav="\n".join(navigation), chapters="\n".join(chapters),
        name=escape(project["name"]), title=escape(project["title"]),
        description=escape(project["description"]),
        width=project["width"], height=project["height"],
        duration=timestamp(project["duration"]), first_note=escape(project["chapters"][0][2]),
    )


if __name__ == "__main__":
    projects = {slug: read_project(slug) for slug in PROJECTS}
    template = Template((ROOT / "page.html").read_text(encoding="utf-8"))
    if OUT.exists():
        shutil.rmtree(OUT)
    shutil.copytree(ROOT / "shared", OUT / "shared")
    for slug in PROJECTS:
        folder = OUT / slug
        folder.mkdir()
        for asset in ("poster.jpg", "city.svg", slug + ".mp4"):
            shutil.copyfile(ROOT / slug / asset, folder / asset)
        (folder / "index.html").write_text(render(slug, "../"), encoding="utf-8")
    (OUT / "index.html").write_text(render(PROJECTS[0], "./"), encoding="utf-8")
