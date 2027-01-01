"""Builds the website: python site/build.py [folder, target/site by default]

Copies the pages of site/ and the README's screenshots, then makes the guide out of docs/first-scene*.md
and docs/guide*.md, the help out of docs/help*.md, and the news out of the changelogs: each text has a single source.
The menu and the footer come from the home page of each language. Stops if a page points to a missing file or anchor.

Needs: pip install markdown-it-py==4.2.0 pillow==12.3.0
"""

import html
import posixpath
import re
import shutil
import subprocess
import sys
import unicodedata
from datetime import date
from pathlib import Path

from markdown_it import MarkdownIt
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
GITHUB = "https://github.com/WowiLoveSchwepps/PlanetStudio/blob/main/"
ONLINE = "https://wowiloveschwepps.github.io/PlanetStudio/"

MONTHS_FR = "janvier février mars avril mai juin juillet août septembre octobre novembre décembre".split()
# "home": folder of the language's home page. Every other path below is also written from the site's root.
LANGS = {
    "en": dict(home="", first="first-scene.md", guide="guide.md", help="help.md", contents="Guide contents", help_contents="On this page", title="{} - PlanetStudio guide", help_title="{} - PlanetStudio", previous="Previous: {}", next="Next: {}", skip="Skip to content",
        news="What's new", news_url="whats-new/", changelog="../CHANGELOG.md", version="Version {}",
        news_intro="What changes in PlanetStudio, version by version. The app offers you the updates when it starts ([how to update](help.md#updating)).",
        older="The previous versions are [on GitHub](https://github.com/WowiLoveSchwepps/PlanetStudio/releases).",
        date=lambda d: f"{d:%B} {d.day}, {d.year}"),
    "fr": dict(home="fr/", first="first-scene.fr.md", guide="guide.fr.md", help="help.fr.md", contents="Sommaire du guide", help_contents="Sur cette page", title="{} - Guide de PlanetStudio", help_title="{} - PlanetStudio", previous="Précédent : {}", next="Suivant : {}", skip="Aller au contenu",
        news="Nouveautés", news_url="nouveautes/", changelog="../CHANGELOG.fr.md", version="Version {}",
        news_intro="Ce qui change dans PlanetStudio, version par version. L'appli te propose elle-même les mises à jour au démarrage ([comment mettre à jour](help.fr.md#mettre-a-jour)).",
        older="Les versions précédentes sont [sur GitHub](https://github.com/WowiLoveSchwepps/PlanetStudio/releases).",
        date=lambda d: f"{'1er' if d.day == 1 else d.day} {MONTHS_FR[d.month - 1]} {d.year}"),
}
MARKDOWN = MarkdownIt("commonmark", {"html": True}).enable("table")
PAGE = """<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<link rel="canonical" href="{online}{url}">
<link rel="alternate" hreflang="{other}" href="{online}{other_url}">
<meta name="theme-color" content="#1b1b1b">
<link rel="icon" href="{root}favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="{root}site.css">
</head>
<body>
<a class="skip" href="#content">{skip}</a>

{header}

<main class="wrap guide" id="content">
<article class="text">
<a class="to-toc" href="#contents">{contents}</a>
<h1>{h1}</h1>
{body}
{pager}</article>
<nav class="toc" id="contents" aria-labelledby="contents-title">
<h2 id="contents-title">{contents}</h2>
<ul>
{toc}
</ul>
</nav>
</main>

{footer}
</body>
</html>
"""


def read(path):
    return path.read_text(encoding="utf-8")


def slug(text):
    ascii_text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", ascii_text).strip("-")


def relative(target, page):
    """Link from a page (its folder) to a path of the site."""
    link = posixpath.relpath("/" + target, "/" + page)
    return link + "/" if target.endswith("/") or not target else link


class Page:
    def __init__(self, file, url, title, sections):
        self.file, self.url, self.title = file, url, title
        self.sections = sections  # [(anchor, title, Markdown)]
        self.anchors = [a for a, _, _ in sections if a] + [a for _, _, text in sections for a in re.findall(r'<a id="([^"]+)">', text)]


def read_article(file, url):
    """A whole file on one page, in parts at each "## " title. Without url, the page is named after its title."""
    title, text = re.match(r"# (.+?)\n(.*)", read(DOCS / file), re.S).groups()
    text = re.sub(r"^\*\[.*\n", "", text, flags=re.M)  # links to the other language, already in the menu
    intro, *parts = re.split(r"^## (.+)\n", text, flags=re.M)
    sections = [(slug(t), t, body) for t, body in zip(parts[::2], parts[1::2])]
    return Page(file, url(title), title, [(None, None, intro), *sections])


def read_guide(lang):
    """One page per line of the guide's table of contents."""
    text = read(DOCS / lang["guide"])
    found = re.findall(r'^<a id="([^"]+)"></a>\n+## ([^\n]+)\n(.*?)(?=^<a id=|\Z)', text, re.S | re.M)
    sections = {anchor: (anchor, title, body) for anchor, title, body in found}
    pages = []
    for line in re.findall(r"^- (.*\]\(#.*)$", text[: text.index("<a id=")], re.M):
        anchors = re.findall(r"\]\(#([^)]+)\)", line)
        title = re.match(r"\[?([^\[\]:]+?)\s*[\]:]", line)[1]
        pages.append(Page(lang["guide"], f"{lang['home']}guide/{slug(title)}/", title, [sections.pop(a) for a in anchors]))
    if sections:
        sys.exit(f"{lang['guide']}: missing from the table of contents: {', '.join(sections)}")
    return pages


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True).stdout.strip()


def release_date(version):
    """Day the version got its title in the changelog, or None before that commit."""
    days = git("log", "--reverse", "--format=%as", "-G", f"^## {re.escape(version)}$", "--", "CHANGELOG.md").split()
    return date.fromisoformat(days[0]) if days else None


def read_changelog(lang):
    """One part per released version. Its lines ("Export: the queue…") are grouped by topic."""
    _, *parts = re.split(r"^## (.+)\n", read(DOCS / lang["changelog"]), flags=re.M)
    sections = [(None, None, lang["news_intro"])]
    for version, text in zip(parts[::2], parts[1::2]):
        if not re.fullmatch(r"\d+\.\d+\.\d+", version):
            continue  # "Unreleased": the site is online before the app
        day = release_date(version)
        body = [f'<p class="date"><time datetime="{day}">{lang["date"](day)}</time></p>'] if day else []
        _, *kinds = re.split(r"^### (.+)\n", text, flags=re.M)
        for kind, lines in zip(kinds[::2], kinds[1::2]):
            topics = {}
            for line in re.findall(r"^- (.+)$", lines, re.M):
                topic, change = re.match(r"(?:(.+?)\s?: )?(.+)", line).groups()
                topics.setdefault(topic or "", []).append(change[0].upper() + change[1:])
            body += [f"### {kind}", '<dl class="changes">\n' + "\n".join(
                f"<div><dt>{html.escape(topic)}</dt>" + "".join(f"<dd>{MARKDOWN.renderInline(c)}</dd>" for c in changes) + "</div>"
                for topic, changes in topics.items()) + "\n</dl>"]
        sections.append((version, lang["version"].format(version), "\n\n".join(body)))
    anchor, title, body = sections[-1]
    sections[-1] = (anchor, title, f'{body}\n\n{lang["older"]}')
    return Page(lang["changelog"], lang["home"] + lang["news_url"], lang["news"], sections)


def without_lead(title, body):
    """The guide repeats each title in bold at the start of the text: "**Photo** : the frame…"."""
    lead = re.match(rf"\s*\*\*{re.escape(title)}\*\*\s?:\s+(\S)", body)
    return lead[1].upper() + body[lead.end():] if lead and lead[1] not in "-*" else body


class Builder:
    def __init__(self, out):
        self.out = out

    def image(self, name):
        """Path of an image of docs/ on the site, and its size. The guide's PNGs become lighter WebPs."""
        path = name if name.startswith("img/") else f"media/guide/{Path(name).stem}.webp"
        with Image.open(DOCS / name) as image:
            if path != name and not (self.out / path).exists():
                (self.out / path).parent.mkdir(parents=True, exist_ok=True)
                image.convert("RGB").save(self.out / path, quality=82, method=6)
            return path, image.size

    def link(self, href, page, pages):
        """Links between the files of docs/ become links between pages of the site, the others lead to GitHub."""
        if re.match(r"[a-z]+:", href):
            return href
        file, _, anchor = href.partition("#")
        targets = [p for p in pages if p.file == (file or page.file)]
        if targets:
            if anchor:
                targets = [p for p in targets if anchor in p.anchors]
                if not targets:
                    sys.exit(f"{page.title}: {file or page.file} has no part #{anchor}")
            target = targets[0].url
            return ("" if target == page.url else relative(target, page.url)) + (f"#{anchor}" if anchor else "")
        return GITHUB + posixpath.normpath("docs/" + file) + (f"#{anchor}" if anchor else "")

    def render(self, text, page, pages):
        tokens = MARKDOWN.parse(text)
        for token in [child for t in tokens for child in t.children or []]:
            if token.type == "link_open":
                token.attrs["href"] = self.link(token.attrs["href"], page, pages)
            elif token.type == "image":
                path, (width, height) = self.image(token.attrs["src"])
                token.attrs.update(src=relative(path, page.url), width=width, height=height, loading="lazy")
        result = MARKDOWN.renderer.render(tokens, MARKDOWN.options, {})
        result = re.sub(r'<p><a id="([^"]+)"></a></p>\n<h3>', r'<h3 id="\1">', result)

        # A paragraph of images becomes a group of captioned figures.
        def figures(match):
            shots = re.findall(r"<img [^>]*>", match[0])
            return '<div class="shots">' + "".join(
                f"<figure>{re.sub(r'alt="[^"]*"', 'alt=""', s)}<figcaption>{re.search(r'alt="([^"]*)"', s)[1]}</figcaption></figure>" for s in shots
            ) + "</div>"

        return re.sub(r"<p>(?:\s*<img [^>]*>)+\s*</p>", figures, result)

    def write(self, code, pages, other_pages, site, contents, title_format):
        """Writes pages that share a table of contents, whose first one is in the menu. site: every page of the language."""
        lang = LANGS[code]
        other = next(c for c in LANGS if c != code)
        menu = pages[0].url.removeprefix(lang["home"])
        home = read(ROOT / "site" / lang["home"] / "index.html")
        for i, page in enumerate(pages):
            def frame(tag):
                part = re.search(rf"<{tag}.*?</{tag}>", home, re.S)[0].replace(' aria-current="page"', "")
                part = part.replace(f'href="{menu}"', f'href="{menu}" aria-current="{"true" if i else "page"}"')
                part = re.sub(
                    r'(href|src)="(?![a-z]+:)([^"]*)"',
                    lambda m: f'{m[1]}="{relative(site_path(lang["home"], m[2]), page.url)}"',
                    part,
                )
                return re.sub(r'(class="lang" href=")[^"]*', rf"\g<1>{relative(other_pages[i].url, page.url)}", part)

            body = []
            for anchor, title, text in page.sections:
                if anchor and len(page.sections) > 1:
                    body.append(f'<h2 id="{anchor}">{html.escape(title)}</h2>')
                elif anchor:
                    body.append(f'<div id="{anchor}"></div>')
                body.append(self.render(without_lead(title, text) if title else text, page, site))

            toc = []
            if len(pages) == 1:
                toc = [f'<li><a href="#{a}">{html.escape(t)}</a></li>' for a, t, _ in page.sections if a]
            for p in pages if len(pages) > 1 else []:
                current = ' aria-current="page"' if p is page else ""
                inner = "".join(f'<li><a href="#{a}">{html.escape(t)}</a></li>' for a, t, _ in p.sections if a)
                inner = f"\n<ul>{inner}</ul>" if p is page and len(p.sections) > 1 else ""
                toc.append(f'<li><a href="{relative(p.url, page.url)}"{current}>{html.escape(p.title)}</a>{inner}</li>')

            pager = ""
            if i:
                pager += f'<a href="{relative(pages[i - 1].url, page.url)}" rel="prev">{html.escape(lang["previous"].format(pages[i - 1].title))}</a>'
            if i + 1 < len(pages):
                pager += f'<a href="{relative(pages[i + 1].url, page.url)}" rel="next">{html.escape(lang["next"].format(pages[i + 1].title))}</a>'
            pager = f'<nav class="pager">{pager}</nav>\n' if pager else ""

            path = self.out / page.url / "index.html"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                PAGE.format(
                    lang=code, other=other, url=page.url, other_url=other_pages[i].url, online=ONLINE, root=relative("", page.url),
                    title=html.escape(title_format.format(page.title)), skip=lang["skip"], contents=contents, h1=html.escape(page.title),
                    header=frame("header"), footer=frame("footer"), body="\n".join(body), toc="\n".join(toc), pager=pager,
                ),
                encoding="utf-8",
            )


def site_path(folder, link):
    """Path from the site's root of a link written in a page of this folder."""
    path = posixpath.normpath(posixpath.join(folder, link))
    path = "" if path == "." else path
    return path + "/" if path and link.endswith("/") else path


def broken_links(out):
    pages = {p: read(p) for p in out.rglob("*.html")}
    ids = {p: set(re.findall(r'\bid="([^"]+)"', text)) for p, text in pages.items()}
    for page, text in pages.items():
        for link in re.findall(r'(?:src|href)="([^"]*)"', text):
            if re.match(r"[a-z]+:", link):
                continue
            file, _, anchor = link.partition("#")
            target = (page.parent / file).resolve() if file else page
            target = target / "index.html" if target.is_dir() else target
            if not target.is_file() or (anchor and anchor not in ids.get(target, ())):
                yield f"{page.relative_to(out).as_posix()}: {link}"


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "target" / "site").resolve()
    shutil.copytree(ROOT / "site", out, dirs_exist_ok=True, ignore=shutil.ignore_patterns("build.py", "__pycache__"))
    shutil.copytree(DOCS / "img", out / "img", dirs_exist_ok=True)

    if git("rev-parse", "--is-shallow-repository") == "true":
        sys.exit("The dates of the versions need the whole history: git fetch --unshallow")
    guides, helps, news = {}, {}, {}
    for code, lang in LANGS.items():
        guides[code] = [read_article(lang["first"], lambda _: lang["home"] + "guide/"), *read_guide(lang)]
        helps[code] = [read_article(lang["help"], lambda title: f"{lang['home']}{slug(title)}/")]
        news[code] = [read_changelog(lang)]
    for name, books in (("guide", guides), ("help", helps), ("changelog", news)):
        if len({tuple((len(p.sections), len(p.anchors)) for p in pages) for pages in books.values()}) > 1:
            sys.exit(f"The {name} does not have the same parts in every language.")
    builder = Builder(out)
    for code, lang in LANGS.items():
        other = next(c for c in LANGS if c != code)
        site = guides[code] + helps[code] + news[code]
        builder.write(code, guides[code], guides[other], site, lang["contents"], lang["title"])
        builder.write(code, helps[code], helps[other], site, lang["help_contents"], lang["help_title"])
        builder.write(code, news[code], news[other], site, lang["help_contents"], lang["help_title"])

    broken = list(broken_links(out))
    if broken:
        sys.exit("Broken links:\n" + "\n".join(broken))
    print(f"{len(list(out.rglob('*.html')))} pages in {out}")


main()
