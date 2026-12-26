# References (GitHub open-source, studied — code not copied)

| Project | What it is | License | How we use it |
|---|---|---|---|
| storytold/cadcraft | Pure-Rust CAD app, DXF/DWG, `cadcraft-cli mcp` agent/MCP interface | MIT OR Apache-2.0 | Drawing engine via MCP; our agents drive it, we do not fork its code |
| ml-rust/mepr | Pure-Rust MEP library: psychrometrics, thermal loads, pipe/duct hydraulics, fire sprinklers | Apache-2.0 | Reference for future HVAC calculation modules |
| awesome-aeco/Awesome-AECO | Curated AECO open-source list (BIM/IFC/CAD/simulation) | Check repo | Discovery list for tools |
| NatLabRockies/EnergyPlus | DOE whole-building energy simulation | BSD-style (check repo) | Reference for energy/HVAC simulation |
| NatLabRockies/OpenStudio | Energy modeling tools on EnergyPlus | Check repo | Reference |
| ladybug-tools/honeybee-energy | Building energy properties -> EnergyPlus/OpenStudio | Check repo | Reference |
| HakanSeven12/OpenCADStudio | Rust 2D drafting / 3D, DWG+DXF | Check repo | Rust CAD reference |
| LibreDWG/libredwg | GNU DWG read/write library | GPL | Reference only; GPL code not copied into this MIT/Apache project |
| qcad/qcad | Open-source 2D CAD, DXF | GPL | Reference only |
| Modelica Buildings Library (LBNL) | Building/HVAC dynamic simulation models | 3-Clause BSD | Reference for HVAC system models |
| EDF-Lab/BuildSysPro | Modelica building/HVAC/energy library | 3-Clause BSD | Reference |
| TBE-ThomasTian/HVAC-for-OpenFOAM | HVAC CFD toolkit for OpenFOAM | GPL-3.0 | Reference only |

Rules we follow: study architecture and ideas freely; copy code only
when the license allows it and attribution is kept; GPL projects are
reference-only for this codebase.
