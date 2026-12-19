# Hotspot tiles for the karhutla demo

NASA FIRMS VIIRS 375 m active fire detections (S-NPP, standard processing) for
Indonesia, 2012 to 2025, cut into gzip CSV squares of one degree by
`karhutla tiles`. `index.json` lists the years covered and the rows and bytes of
each square. Every row of the source files is kept, with the columns the
library reads.

Source: NASA Fire Information for Resource Management System (FIRMS),
https://firms.modaps.eosdis.nasa.gov/. We acknowledge the use of data from
NASA's FIRMS, part of NASA's Earth Science Data and Information System (ESDIS).

## Places and Brazil

- `places/`: names and simplified outlines for the demo's search by name (schema
  `karhutla.places/1`). Indonesia: Badan Pusat Statistik (BPS), COD-AB Indonesia version 01
  (2020), through OCHA ROAP on HDX, CC BY-IGO. Brazil: IBGE and OCHA ROLAC through
  geoBoundaries (gbOpen ADM2, 2020), CC BY 3.0 IGO. Simplified to about 50 m.
- `bra/`: S-NPP hotspot tiles for central and northern Brazil, 2012 to 2025
  (NASA FIRMS, made by `karhutla tiles`).
