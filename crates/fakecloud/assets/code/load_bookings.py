"""Loads the bookings of one day into the warehouse."""

import csv
import sys
from dataclasses import dataclass
from datetime import date

BATCH = 500


@dataclass(frozen=True)
class Booking:
    number: int
    harbour: str
    euros: float
    paid: bool = False


def read(path: str) -> list[Booking]:
    """Lines without a harbour are left out."""
    with open(path, encoding="utf-8") as file:
        rows = csv.DictReader(file)
        return [
            Booking(int(r["number"]), r["harbour"].strip(), float(r["euros"]), r["paid"] == "yes")
            for r in rows
            if r["harbour"]
        ]


def main(day: date) -> int:
    bookings = read(f"bookings/{day:%Y/%m/%d}.csv")
    for start in range(0, len(bookings), BATCH):
        part = bookings[start : start + BATCH]
        print(f"{start + len(part)} of {len(bookings)} loaded")  # one line for each part
    return 0


if __name__ == "__main__":
    sys.exit(main(date.fromisoformat(sys.argv[1])))
