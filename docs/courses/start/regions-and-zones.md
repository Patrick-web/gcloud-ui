# Where does it run?

Google Cloud from zero, lesson 3 · 3 minute read

## It is a real place

Your files are not floating anywhere. They are on machines, in buildings, in particular places.

A **region** is one of those places, such as London or Tokyo. When you make something, you often choose its region.

## Choose near your people

Information takes time to travel. A shop whose customers are in Britain answers them faster from London than from Sydney.

Some laws also say where information about people may be kept. That can decide the region for you.

**Your turn.** Northwind’s customers are nearly all in Britain. Where should the shop’s files go?

- Anywhere, the internet is fast.
  - It is fast, not instant. Distance still adds waiting.
- **In a region near Britain, such as London.** ✓
  - Yes. A shorter trip, and the files stay where Northwind expects them.

## Zones: parts of a region

Each region is split into **zones**. A zone can fail on its own, for example if it loses power, without the others going with it.

A thing that lives in one zone stops when that zone stops. A thing spread over several zones can carry on. Some services do the spreading for you; for others you must ask.

> **Diagram 1.** Shows: the London region with three zones. Zone A has no power; B and C still answer. Highlighted: B and C.

## Keep this one idea

A region is where. A zone is a part of it that can fail alone.

---

Sources, checked 2026-12-31:

- [Geography and regions](https://cloud.google.com/docs/geography-and-regions): regions, zones and failure
