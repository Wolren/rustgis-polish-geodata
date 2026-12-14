# Roadmap

_Stan na 2026-12-14, wtyczka 0.4.0, RustGIS 0.10.0._

Cel: jedna wtyczka do RustGIS, która kondensuje polskie dane, dzieli je najpierw według instytucji,
potem według tematu, i którą całą da się sterować przez MCP albo przez panel.

## Zrobione

### Zakładka i zasada

- 252 polecenia i 16 narzędzi. Każde polecenie deklaruje argumenty w `params`, a `katalog` wypisuje
  usługi i zbiory dla agenta. Wtyczka wymaga RustGIS 0.10.0, bo używa wskazania miejsca na mapie,
  listy rozwijanej w panelu, okien parametrów poleceń, statystyk stref w układzie warstwy,
  zestawów rzeźby (`raster.reliefPreset`), atrybucji warstwy (`layer.credit`), dokładnego odczytu
  warstwy w jej układzie (`host.features` z `crs`) i rozróżnienia warstwy czytanej w miejscu
  (`loaded`/`streamed`).
- Jedna zasada trzyma wstęgę: polecenie pokazuje coś od razu, narzędzie pobiera w tle z postępem.
- `statystyki` liczy raster pod warstwą poligonową (średnia, minimum, maksimum, suma, liczba,
  odchylenie) w układzie obu warstw, więc działki i model w PL-1992 zostają w metrach. Obszar z ramki
  i z prostokąta to jedno polecenie `obszar-json`: panel wskazuje ramkę, skrypt podaje `bbox` albo
  `geojson`.

### Usługi i dane

- WMS (108 nakładek, w tym Wody Polskie i Cartomatic), WFS (268 zbiorów krajowych), WCS (8 pokryć
  GUGiK), WMTS (szablon GetTile albo adres capabilities) i dowolne WCS przez `dodaj-wcs`.
- Rejestr EZiUDP: 3 296 usług (1 742 WMS, 1 554 WFS), wyszukiwanie `euziudp`, pobieranie
  `rejestr-pobierz`, polecenia powiatowe `bdot500` i `gesut` (panel, kod TERYT albo widok; WMS jako
  nakładka, sam WFS czytany z własnej usługi).
- Skorowidze, paczki, ortofoto, NMT 1 m i 5 m, CSV geokodowania, ULDK, GDOŚ, PIG.

### Pobieranie

- 10 000 obiektów domyślnie, 50 000 po potwierdzeniu, bez limitu z zaznaczeniem **Bez limitu
  obiektów**; przedstartowy licznik usunięty, przebieg zatrzymuje się na progu albo na limicie MB.
- Cache stron gzip (7 dni, 33 MB dla wszystkich gmin), zapis warstwy do GeoPackage (`zapisz-gpkg`),
  rejestr i WFS powiatowy do 50 000 obiektów.

### CRS i osie

- WFS GUGiK (lat, lon), KINR (lon, lat, 2180), Osnowa (2180 bez filtra), rejestr (2180 albo stopnie).
- Odpowiedź 2180 jest składana w stopnie po pudełku obszaru; para niejednoznaczna zostaje w metrach
  z ostrzeżeniem. Retry pudełka lat-first i normalizacja osi.

### Interfejs i testy

- Panel z drzewem 16 województw, 380 powiatów, 2 479 gmin; obszar z PRG, rysowanie, zaznaczenie,
  przycinanie do granicy. Formularze mają domyślne wartości.
- Polecenie `dodaj-usluge` dodaje warstwę WMS albo typ WFS z adresu spoza katalogów, z formularzem
  rodzaju, adresu, warstwy i nazwy; WFS bierze obiekty z widoku. Po usunięciu usług IMGW
  zwolniły się cztery miejsca w limicie poleceń.
- LIDAR: aplikacja czyta LAS 1.0-1.4 i LAZ (także COPC) jako chmurę punktów w miejscu, widok po
  widoku; zmierzone 2026-11-16 na syntetycznym LAS: 6 obiektów. Skorowidze LIDAR 2010-2026 są na
  liście narzędzia skorowidzów (4 obiekty nad obszarem testowym). Brakuje masowego dodania katalogu
  z pobranymi kafelkami, a na to nie ma już miejsca w limicie poleceń.
- Pobranie powiatu i rejestru stronicuje po cztery żądania naraz, jak narzędzia zestawów, a lista
  typów i schemat idą z cache. Na lokalnym WFS z 9 000 działek: 5,39 s i 15 żądań przed, 1,82 s i 11
  po. Przy 1,6 s na żądanie u GUGiK zysk jest większy, bo to oczekiwanie się nakłada.
- RustGIS 0.7.0: ramka z mapy w panelu (`ramka` i `obszar-ramka`) zastąpiła warstwę grafiki, więc
  zniknęły `obszar-prostokat` i `obszar-przejmij` wraz z czekającym przeciągnięciem. Okna parametrów
  otwierają się dla `dem`, pokryć WCS, danych powiatowych, `geokoduj`, `dzialka-id` i `zrodla`.
  Trzy przyciski modelu w panelu mają własne polecenia `dem-panel*`, bo 0.7.0 otwiera okno także
  z przycisku panelu. Wygląd modelu to lista rozwijana.
- RustGIS 0.10.0: model cieniowany zestawem rzeźby (`raster.reliefPreset`, lista **Relief preset**
  w panelu; bez zestawu zostaje dotychczasowy szary hillshade), każdy raster z GUGiK dostaje
  atrybucję (`layer.credit`), kopia granicy przycinania idzie w układzie warstwy (`host.features`
  z `crs: layer`, więc bez przeliczenia przez WGS 84), a warstwa czytana w miejscu nie jest czytana
  w całości (tylko zaznaczenie).
- Narzędzie `pobierz-model` pobiera siatkę EVRF2007 albo NMPT w tle, z postępem i Anuluj; przycisk
  modelu bierze ją potem z cache od razu. Polecenie modelu trzyma okno przez całe pobieranie, a host
  przerywa polecenie po 120 s, więc duża siatka idzie przez narzędzie.
- Model 5 m jest naprawdę 5 m: ten WCS czyta `WIDTH`/`HEIGHT` jako liczbę pikseli, więc pole podane
  w metrach nadpisywało `RESX` i wracała siatka 1 m. Adres podaje teraz tylko `RESX`/`RESY`; siatka
  jest 25 razy mniejsza, a szacunek zgadza się z tym, co wysyła usługa.
- Ustawienia panelu (próg i przycinanie do jednostki) idą do `host.settings`, więc aktualizacja je
  trzyma, a odinstalowanie kasuje. Każda komenda kopiuje je do cache, skąd czyta je narzędzie.
- 222 testów (1 ignorowany), e2e na żywym RustGIS: 25/25 (WCS, obszar, cache, odmowy).
- CI na Ubuntu, macOS i Windows: testy, manifest, README, pakowanie. Paczka zawiera binarkę Windows
  i Linux (cross-build zig); macOS czeka na SDK.

## Następne

### Rejestr WFS

- **Sonda osi** (`tools/eziudp_axis.py`): dla każdej z 1 554 usług WFS zapisuje przyjęty porządek
  pudełka i jednostki odpowiedzi do `data/eziudp-axis.json`, żeby pierwsze żądanie szło od razu we
  właściwym porządku. Skrypt gotowy; pierwsze usługi GIS-Expert zwracają 400 na GetFeature, więc
  builder żądania musi dokładnie powtórzyć `page_url` z `egib.rs` (TYPENAME, MAXFEATURES,
  STARTINDEX, wersja 1.1.0 po 400). Pełny przebieg: około 15-40 minut na 8 wątkach.
- **Typy z rejestru**: 164 z 1 554 adresów mają zapisany typ; `tools/wfs_more.py` uzupełnia resztę
  (około 40 minut).

### Wydanie

- **macOS**: link wymaga SDK (Security, CoreFoundation); lokalnie brak. Ścieżka to runner macOS w CI.
- **Tag 0.4.0**: wymaga zgody; publikuje paczkę i wpis w rejestrze.
- **E2E w CI**: obecny e2e jest harnessem w `D:/Scratch/dsh`; warto przenieść do repo i uruchamiać
  na żywych usługach po harmonogramie.

### Host (RustGIS)

- R1 utrata projektu, R3 nazwy warstw, R6 wyprane style, R12 nagłówki dla usług z poświadczeniami.
- Logowanie usług: `plugins.rs` odrzuca `connection` wskazujące połączenie usługowe
  ("plugins can't use a saved web-service connection's login"), więc klucz do WMS/WFS zostaje po
  stronie aplikacji (New Connection + connection.login + Add Service). Połączenia baz i S3 przechodzą,
  bo warunek sprawdza `is_service`. Propozycja upstream: zgoda użytkownika przy pierwszym użyciu
  zapisanego połączenia przez wtyczkę.
- Brak pola `shortcut` w `CommandDecl` manifestu wtyczki, więc wtyczka nie zadeklaruje skrótu
  klawiszowego dla swoich poleceń; do zgłoszenia upstream.
- #2285 ASCII grid z adresu WCS: `crs` dla siatki i rozpoznanie nagłówka ESRI w sniffie, żeby pokrycie
  szło przez `layer.addUrl`. Wtedy model bez GeoTIFF-u nie potrzebuje narzędzia pobierającego w tle.
- Otwieranie panelu z polecenia; menu kontekstowe wtyczek.

### Odłożone

- CSW: krajowy CSW odrzuca zapytania z ograniczeniem (CQL i Filter kończą się wyjątkiem).
- ATOM: linki GUGiK `httpauth` zwracają pusty feed albo 401.
- Poświadczenia: czekają na nagłówki w `map.addTiles` i `service.add`.
