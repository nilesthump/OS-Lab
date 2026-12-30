"""Build a self-contained OS-Lab Pages site. Only _site is deployed."""
from hashlib import sha256
from html import escape
import json
from pathlib import Path
import shutil
from string import Template

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "_site"
# Project -> scene URL -> (label, source folder relative to the project).
# The first project is the home page. Each project's first scene is its default.
PROJECTS = {
    "ElevatorSchedule": {"": ("", "")},
    "TrafficSim": {
        "Roundabout": ("复杂环岛", "Roundabout"),
        "Crossroads": ("十字路口", ""),  # Preserve the original MP4 and poster URLs.
    },
    "FileExplorer": {
        "": ("常用操作", ""),  # The original recording lives at the project URL.
        "MultiWindow": ("多窗口协作", "MultiWindow"),
    },
    "RustOS": {"": ("", "")},
}


def read_project(folder):
    data = json.loads((ROOT / folder / "project.json").read_text(encoding="utf-8"))
    times = [row[0] for row in data["chapters"]]
    if not times or times[0] != 0 or times != sorted(set(times)) or times[-1] >= data["duration"]:
        raise ValueError(f"{folder}: chapters must start at zero and increase within the video")
    return data


def timestamp(seconds):
    minutes, rest = divmod(round(seconds), 60)
    return f"{minutes:02}:{rest:02}"


def versioned(filename):
    data = (ROOT / "shared" / filename).read_bytes()
    return f"shared/{filename}?v={sha256(data).hexdigest()[:10]}"


def scene_switcher(slug, scene, prefix):
    if len(PROJECTS[slug]) == 1:
        return '<span class="badge"><svg><use href="#film"/></svg>实机演示</span>'
    links = []
    for key, (label, _) in PROJECTS[slug].items():
        current = ' aria-current="page"' if key == scene else ""
        path = (Path(slug) / key).as_posix()
        links.append(
            f'<a href="{prefix}{path}/"{current}>'
            f'<svg aria-hidden="true"><use href="#{key or slug}"/></svg>{escape(label)}</a>'
        )
    return '<div class="scenes" role="navigation" aria-label="切换演示场景">' + "".join(links) + '</div>'


def source_dir(slug, scene):
    return Path(slug) / PROJECTS[slug][scene][1]


def render(slug, prefix, scene=None):
    if scene is None:
        scene = next(iter(PROJECTS[slug]))
    folder = source_dir(slug, scene)
    project = demos[folder]
    navigation = []
    for key, scenes in PROJECTS.items():
        default = demos[source_dir(key, next(iter(scenes)))]
        current = ' aria-current="page"' if key == slug else ""
        navigation.append(
            f'<a href="{prefix}{key}/"{current}><svg aria-hidden="true">'
            f'<use href="#{key}"/></svg>{escape(default["name"])}'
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
        root=prefix, slug=slug, directory=f"{prefix}{folder.as_posix()}/",
        video=folder.name + ".mp4",
        heading=escape(project["name"] if len(PROJECTS[slug]) > 1 else project["title"]),
        switcher=scene_switcher(slug, scene, prefix),
        nav="\n".join(navigation), chapters="\n".join(chapters),
        title=escape(project["title"]), description=escape(project["description"]),
        width=project["width"], height=project["height"],
        duration=timestamp(project["duration"]), first_note=escape(project["chapters"][0][2]),
    )


if __name__ == "__main__":
    folders = [source_dir(slug, scene) for slug, scenes in PROJECTS.items() for scene in scenes]
    demos = {folder: read_project(folder) for folder in folders}
    template = Template((ROOT / "page.html").read_text(encoding="utf-8"))
    if OUT.exists():
        shutil.rmtree(OUT)
    shutil.copytree(ROOT / "shared", OUT / "shared")
    for source in demos:
        (OUT / source).mkdir(parents=True, exist_ok=True)
        for asset in ("poster.jpg", "city.svg", source.name + ".mp4"):
            shutil.copyfile(ROOT / source / asset, OUT / source / asset)
    for slug, scenes in PROJECTS.items():
        folder = OUT / slug
        (folder / "index.html").write_text(render(slug, "../"), encoding="utf-8")
        for scene in scenes:
            if scene:
                (folder / scene).mkdir(exist_ok=True)
                (folder / scene / "index.html").write_text(render(slug, "../../", scene), encoding="utf-8")
    (OUT / "index.html").write_text(render(next(iter(PROJECTS)), "./"), encoding="utf-8")
