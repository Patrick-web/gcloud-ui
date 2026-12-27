# Bookings pipeline

Loads the bookings of **one day** into the warehouse, every night at 02:00.

- `load_bookings.py` reads the file of the day
- `main.go` answers which berths are free

```python
main(date(2026, 12, 24))
```

See [the runbook](https://northwind.example.com/runbook) when a night failed.
