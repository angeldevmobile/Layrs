import asyncio
import os
import re
from dataclasses import dataclass, field

FS, RS = "\x1f", "\x1e"
NETWORK_TIMEOUT = 120
FRIENDLY = [
    ("Not possible to fast-forward", "Tu rama y la remota se separaron: hay commits en las dos. Únelas para seguir."),
    ("fetch first", "El remoto tiene commits que tú no tienes. Trae los cambios antes de enviar."),
    ("non-fast-forward", "El remoto tiene commits que tú no tienes. Trae los cambios antes de enviar."),
    ("Could not read from remote", "No se pudo conectar con el remoto. Revisa la conexión y los permisos."),
    ("Authentication failed", "El remoto rechazó las credenciales."),
    ("terminal prompts disabled", "El remoto pide usuario y contraseña; configura un gestor de credenciales."),
    ("would be overwritten", "Tienes cambios locales en archivos que llegan del remoto. Confírmalos o guárdalos en "
                             "stash antes de traer."),
    ("Automatic merge failed", "La unión tiene conflictos. Resuélvelos en tu editor, márcalos como resueltos y "
                               "confirma, o abandona la unión."),
]


class GitError(Exception):
    def __init__(self, message, output=""):
        super().__init__(message)
        self.output = output or message


class Unmerged(GitError):
    def __init__(self, name):
        super().__init__(f"La rama {name} tiene commits que no están en ninguna otra rama.")
        self.name = name


@dataclass(frozen=True)
class Commit:
    hash: str
    short: str
    author: str
    email: str
    time: int
    subject: str
    refs: tuple = ()


@dataclass(frozen=True)
class FileStat:
    path: str
    added: int | None
    removed: int | None


@dataclass(frozen=True)
class Detail:
    commit: Commit
    body: str
    files: tuple = field(default_factory=tuple)


@dataclass(frozen=True)
class Branch:
    name: str
    short: str
    time: int
    current: bool
    remote: bool
    upstream: str
    track: str


@dataclass(frozen=True)
class Stash:
    ref: str
    hash: str
    time: int
    branch: str
    message: str
    base: str = ""


@dataclass(frozen=True)
class Sync:
    branch: str
    remote: str = ""
    upstream: str = ""
    ahead: int = 0
    behind: int = 0
    gone: bool = False


@dataclass(frozen=True)
class Change:
    path: str
    code: str
    staged: bool


class Repo:
    def __init__(self, root):
        self.root = root

    @classmethod
    async def open(cls, path):
        top = await run(path, "rev-parse", "--show-toplevel")
        return cls(top.strip())

    @property
    def name(self):
        return os.path.basename(self.root.rstrip("/\\"))

    async def git(self, *args, check=True, timeout=None, quiet=False):
        return await run(self.root, *args, check=check, timeout=timeout, quiet=quiet)

    async def tips(self):
        out = await self.git("for-each-ref", "--format=%(objectname)", "refs/heads", "refs/remotes", "refs/tags")
        head = await self.git("rev-parse", "-q", "--verify", "HEAD", check=False)
        return head.strip() + " " + " ".join(sorted(out.split()))

    async def remotes(self):
        return (await self.git("remote")).split()

    async def sync(self):
        branch = (await self.git("symbolic-ref", "--quiet", "--short", "HEAD", check=False)).strip()
        if not branch:
            return Sync("")
        remote = (await self.git("config", f"branch.{branch}.remote", check=False)).strip()
        upstream = (await self.git("rev-parse", "--abbrev-ref", f"{branch}@{{upstream}}", check=False)).strip()
        if not remote:
            return Sync(branch)
        if not upstream:
            return Sync(branch, remote, "", gone=True)
        counts = await self.git("rev-list", "--left-right", "--count", f"HEAD...{upstream}")
        ahead, behind = (int(n) for n in counts.split())
        return Sync(branch, remote, upstream, ahead, behind)

    async def merging(self):
        out = await self.git("rev-parse", "-q", "--verify", "MERGE_HEAD", check=False)
        return bool(out.strip())

    async def fetch(self, quiet=False):
        await remote_op(self.git("fetch", "--all", "--prune", timeout=NETWORK_TIMEOUT, quiet=quiet))

    async def pull(self, merge=False):
        mode = ["--no-rebase", "--no-edit"] if merge else ["--ff-only"]
        await remote_op(self.git("pull", *mode, timeout=NETWORK_TIMEOUT))

    async def push(self, sync):
        if sync.upstream and not sync.gone:
            target = sync.upstream.removeprefix(f"{sync.remote}/")
            await remote_op(self.git("push", sync.remote, f"HEAD:refs/heads/{target}", timeout=NETWORK_TIMEOUT))
            return
        remote = sync.remote or (await self.remotes() or [""])[0]
        if not remote:
            raise GitError("Este repositorio no tiene ningún remoto.")
        await remote_op(self.git("push", "-u", remote, sync.branch, timeout=NETWORK_TIMEOUT))

    def merge_message(self):
        try:
            with open(os.path.join(self.root, ".git", "MERGE_MSG"), encoding="utf-8", errors="replace") as f:
                return f.readline().strip()
        except OSError:
            return ""

    def has_markers(self, path):
        try:
            with open(os.path.join(self.root, path), encoding="utf-8", errors="replace") as f:
                return any(line.startswith(("<<<<<<< ", ">>>>>>> ")) for line in f)
        except OSError:
            return False

    async def abort_merge(self):
        await self.git("merge", "--abort")

    async def head(self):
        out = await self.git("symbolic-ref", "--quiet", "--short", "HEAD", check=False)
        return out.strip() or (await self.git("rev-parse", "--short", "HEAD")).strip()

    async def log(self, limit=None):
        fmt = FS.join(["%H", "%h", "%an", "%ae", "%at", "%s", "%D"]) + RS
        args = ["log", f"--format={fmt}", "--no-color"]
        if limit:
            args.append(f"-n{limit}")
        out = await self.git(*args, check=False)
        return [_commit(part) for part in out.split(RS) if part.strip()]

    async def detail(self, commit):
        fmt = FS.join(["%H", "%h", "%an", "%ae", "%at", "%s", "%D", "%b"]) + RS
        out = await self.git("show", f"--format={fmt}", "--numstat", "--no-color", commit)
        head, _, numstat = out.partition(RS)
        parts = head.split(FS)
        files = []
        for line in numstat.strip().splitlines():
            added, removed, path = line.split("\t", 2)
            files.append(FileStat(path, _int(added), _int(removed)))
        return Detail(_commit(FS.join(parts[:7])), parts[7].strip(), tuple(files))

    async def branches(self):
        fmt = FS.join(["%(refname)", "%(refname:short)", "%(objectname:short)", "%(committerdate:unix)", "%(HEAD)",
                       "%(upstream:short)", "%(upstream:track)"])
        out = await self.git("for-each-ref", f"--format={fmt}", "refs/heads", "refs/remotes")
        result = []
        for line in out.splitlines():
            ref, name, short, time, head, upstream, track = line.split(FS)
            if ref.endswith("/HEAD"):
                continue
            result.append(Branch(name, short, int(time or 0), head == "*", ref.startswith("refs/remotes/"),
                                 upstream, track.strip("[]")))
        return result

    async def status(self):
        out = await self.git("status", "--porcelain=v1", "-z", "--untracked-files=all")
        entries = out.split("\0")
        result = []
        i = 0
        while i < len(entries):
            entry = entries[i]
            i += 1
            if len(entry) < 4:
                continue
            x, y, path = entry[0], entry[1], entry[3:]
            if x in "RC":
                i += 1
            if x == "?":
                result.append(Change(path, "?", False))
                continue
            if "U" in (x, y) or x == y == "D" or x == y == "A":
                result.append(Change(path, "!", False))
                continue
            if x not in " ?":
                result.append(Change(path, x, True))
            if y != " ":
                result.append(Change(path, y, False))
        return result

    async def diff(self, change):
        if change.code == "?":
            full = os.path.join(self.root, change.path)
            try:
                with open(full, encoding="utf-8", errors="replace") as f:
                    text = f.read(2_000_000)
            except OSError as e:
                raise GitError(str(e)) from e
            return [f"+{line}" for line in text.splitlines()]
        args = ["diff", "--no-color", "--no-ext-diff"]
        if change.staged:
            args.append("--cached")
        out = await self.git(*args, "--", change.path)
        return out.splitlines()

    async def commit_diff(self, commit, path):
        out = await self.git("show", "--format=", "--no-color", "--no-ext-diff", commit, "--", path)
        return out.splitlines()

    async def stage(self, path):
        await self.git("add", "--", path)

    async def unstage(self, path):
        await self.git("restore", "--staged", "--", path)

    async def commit(self, message):
        await self.git("commit", "-m", message)

    async def switch(self, branch):
        await self.git("switch", branch)

    async def create_branch(self, name, start=None, remote=False, switch=True):
        name = (await self.git("check-ref-format", "--branch", name)).strip()
        args = (["switch", "-c", name] if switch else ["branch", name]) + ([start] if start else [])
        if remote:
            args.append("--track")
        await self.git(*args)
        return name

    async def delete_branch(self, name, force=False):
        try:
            await self.git("branch", "-D" if force else "-d", name)
        except GitError as e:
            if "not fully merged" in e.output:
                raise Unmerged(name) from None
            raise

    async def stashes(self):
        out = await self.git("stash", "list", f"--format=%gd{FS}%H{FS}%ct{FS}%gs")
        result = []
        for line in out.splitlines():
            ref, hash, time, subject = line.split(FS, 3)
            result.append(Stash(ref, hash, int(time), *_stash_subject(subject)))
        return result

    async def stash_patch(self, stash):
        out = await self.git("stash", "show", "-p", "--include-untracked", "--no-color", "--no-ext-diff",
                             await self._stash_ref(stash))
        files, current = {}, None
        for line in out.splitlines():
            if line.startswith("diff --git "):
                current = line.rsplit(" b/", 1)[-1]
                files[current] = []
            if current is not None:
                files[current].append(line)
        return files

    async def stash_push(self, message=""):
        args = ["stash", "push", "--include-untracked"]
        if message:
            args += ["-m", message]
        await self.git(*args)

    async def stash_apply(self, stash, drop=False):
        verb, ref = "pop" if drop else "apply", await self._stash_ref(stash)
        try:
            await self.git("stash", verb, "--index", ref)
            return True
        except GitError as e:
            if "--index" not in str(e):
                raise
        await self.git("stash", verb, ref)
        return False

    async def stash_drop(self, stash):
        await self.git("stash", "drop", await self._stash_ref(stash))

    async def _stash_ref(self, stash):
        for current in await self.stashes():
            if current.hash == stash.hash:
                return current.ref
        raise GitError("ese stash ya no existe")


async def run(cwd, *args, check=True, timeout=None, quiet=False):
    env = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "LC_ALL": "C"}
    if quiet:
        env.update({"GCM_INTERACTIVE": "never", "GIT_ASKPASS": "echo", "SSH_ASKPASS": "echo",
                    "GIT_SSH_COMMAND": "ssh -o BatchMode=yes"})
    try:
        proc = await asyncio.create_subprocess_exec(
            "git", "-c", "core.quotepath=false", *args, cwd=cwd, env=env,
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE)
    except FileNotFoundError as e:
        raise GitError("no se encontró el programa git") from e
    try:
        out, err = await asyncio.wait_for(proc.communicate(), timeout)
    except asyncio.TimeoutError:
        proc.kill()
        await proc.wait()
        raise GitError(f"git {args[0]} tardó más de {timeout} s y se canceló.") from None
    except asyncio.CancelledError:
        proc.kill()
        raise
    if check and proc.returncode != 0:
        message = err.decode("utf-8", "replace").strip() or f"git {args[0]} falló"
        raise GitError(message, message + "\n" + out.decode("utf-8", "replace"))
    return out.decode("utf-8", "replace")


async def remote_op(work):
    try:
        return await work
    except GitError as e:
        for needle, text in FRIENDLY:
            if needle in e.output:
                raise GitError(text, e.output) from None
        raise GitError(re.sub(r"\n\s*\n", "\n", str(e)).strip(), e.output) from None


def _commit(text):
    parts = text.strip("\n").split(FS)
    refs = tuple(r.strip() for r in parts[6].split(",") if r.strip()) if len(parts) > 6 else ()
    return Commit(parts[0], parts[1], parts[2], parts[3], int(parts[4]), parts[5], refs)


def _stash_subject(subject):
    head, _, rest = subject.partition(": ")
    branch = head.removeprefix("WIP on ").removeprefix("On ")
    if head.startswith("WIP on "):
        return branch, "", rest.split(" ", 1)[-1]
    return branch, rest, ""


def _int(value):
    return None if value == "-" else int(value)
