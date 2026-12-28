"""Report Windows loader imports that cannot be resolved on the CI runner."""

import ctypes
import sys

import pefile


def main(executable):
    with pefile.PE(executable, fast_load=True) as image:
        image.parse_data_directories(
            directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]]
        )
        for entry in getattr(image, "DIRECTORY_ENTRY_IMPORT", []):
            name = entry.dll.decode("ascii")
            try:
                # Resolve imports against the runner's installed Windows libraries.
                library = ctypes.WinDLL(name, winmode=0x800)
            except OSError as error:
                print(f"{name}: {error}")
                continue
            for symbol in entry.imports:
                key = symbol.name.decode("ascii") if symbol.name else symbol.ordinal
                try:
                    library[key]
                except (AttributeError, OSError):
                    print(f"Missing import: {name}!{key}")


if __name__ == "__main__":
    main(sys.argv[1])
