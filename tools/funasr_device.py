"""Device selection and cache checks for the FunASR sidecar."""
from pathlib import Path


def model_source(repo, fallback, required, *, offline, snapshot,
                 mirror=None, mirror_revision=None):
    """Use a previously verified native mirror, otherwise ModelScope cache.

    The optional native-owned mirror exists only after explicit user choice
    and full verification of the pinned checkpoint SHA-256 values. Prefer
    these verified bytes when present, so a corrupt primary cache does not
    mask a newly installed mirror. Manual launches that omit it retain their
    existing ModelScope behavior.
    """
    if mirror and mirror_revision:
        root = Path(mirror)
        try:
            if ((root / ".mc-verified-revision").read_text(encoding="ascii").strip() == mirror_revision
                    and all((root / name).is_file() and (root / name).stat().st_size > 0
                            for name in required)):
                return str(root)
        except (OSError, UnicodeError):
            pass

    source_error = None
    try:
        root = Path(snapshot(repo, revision="master", local_files_only=True))
        if all((root / name).is_file() and (root / name).stat().st_size > 0 for name in required):
            return str(root)
    except Exception as error:
        source_error = error

    if offline:
        if source_error is not None:
            raise source_error
        raise FileNotFoundError("Incomplete cached ASR checkpoint")
    return fallback


def device_candidates(requested: str, torch_module) -> list[str]:
    if requested != "auto":
        return [requested]
    if torch_module.cuda.is_available():
        return ["cuda:0", "cpu"]
    mps = getattr(getattr(torch_module, "backends", None), "mps", None)
    if mps and mps.is_built() and mps.is_available():
        return ["mps", "cpu"]
    return ["cpu"]


def run_with_device_fallback(loader, requested: str, torch_module, on_error=None):
    """Run loader(device), retrying CPU when an automatic accelerator fails."""
    last_error = None
    for device in device_candidates(requested, torch_module):
        try:
            return device, loader(device)
        except Exception as error:  # model/runtime exceptions vary by backend
            last_error = error
            if on_error:
                on_error(device, error)
    if last_error:
        raise last_error
    raise RuntimeError("no FunASR device candidates")
