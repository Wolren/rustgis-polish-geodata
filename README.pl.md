# Polish Geodata: polskie dane geodezyjne w RustGIS

Wersja polska. Wersja angielska, wysyłana w paczce: [README.md](README.md).

Jedna zakładka z polskimi danymi publicznymi: podkładami, pokryciami WCS, działkami, adresami,
granicami, obszarami chronionymi, geologią, modelami wysokości i przeszukiwalnym rejestrem 3 296
adresów WMS i WFS.

## Instalacja

- **Z paczki:** zainstaluj `polish-geodata-0.2.1.rgplugin` przez **Plugins › Plugin Manager › Install from file**.
- **Z folderu:** wskaż `dist\polish-geodata` przez **Plugins › Plugin Manager › Settings › Add Plugin
  Folder…**.
- **Bez instalacji:**

```powershell
rustgis-cli run --plugin .\dist\polish-geodata --sample --cmd 'plugin:polish-geodata/obszar-widok={}'
```

Wtyczka to jeden statyczny plik `.exe`, który RustGIS uruchamia przy każdym wywołaniu. Nie wymaga
Pythona ani GDAL-a. Wymaga RustGIS 0.5.0 lub nowszego.

## Zakładka

| Grupa | Co zawiera |
| --- | --- |
| **Podkłady** | 4 mapy rastrowe, 4 nakładki wektorowe i dowolny WMTS: ortofoto, BDOT10k, działki, adresy, granice |
| **Obszar** | obszar z widoku, rysowanie, anulowanie, usuwanie; ramkę wskazuje panel |
| **Narzędzia** | panel i przycinanie do granicy |
| **WMS (podgląd)** | GUGiK (76), mapy historyczne (11), geologia PIG (11), NID (4), BDL (4), pozostałe instytucje (w tym IMGW 4 i GUS 2), **Więcej map** (Wody Polskie 30, Cartomatic 45), **Rejestr** (6), **Dane powiatowe** (BDOT500, GESUT) |
| **WCS (pokrycia)** | osiem pokryć w dwóch menu: trzy serie ortofoto, pięć modeli terenu i pokrycia |
| **Pobieranie** | siedem narzędzi WFS, cztery narzędzia paczek, ochrona przyrody (GDOŚ) |
| **Wysokości** | trzy modele wysokości, styl, teren 3D, jego wyłączenie i statystyki stref |
| **Wyszukiwanie** | działka, adres, wysokość, znajdź usługę, aktualizacja rejestru |

![Zakładka Polish Geodata](assets/ribbon-pl.png)

![Menu Rejestr](assets/register-en.png)

![Działki powiatu z tabelą atrybutów](assets/attributes-en.png)

Zakładkę trzyma jedna zasada: **polecenie pokazuje coś od razu, narzędzie pobiera w tle**, z
postępem i przyciskiem Anuluj. Wyjątkiem są polecenia wysokości i pokryć WCS, bo narzędzie nie umie
dodać warstwy rastrowej.

## Obszar

Narzędzie pobierania wymaga warstwy obszaru. Cztery przyciski i jedno wskazanie w panelu tworzą jedną:

| Przycisk | Co robi |
| --- | --- |
| **Obszar z widoku** | zapisuje bieżący widok jako obszar, dokładnie to, co widać |
| **Narysuj obszar** | rysuje poligon, a pobieranie idzie za kształtem |
| **Anuluj** | wyłącza narzędzie rysowania i zostawia mapę w trybie przeglądania |
| **Usuń obszar** | zaczyna od pustej warstwy |
| **Obszar ramką** (panel) | przeciąga ramkę na mapie, a ramka staje się obszarem |

Ramka w panelu prosi RustGIS 0.8.0 o miejsce na mapie, więc wtyczka nie czyta już warstwy grafiki.
Jedno przeciągnięcie zapisuje stopnie w warstwie obszaru od razu, bez czekania na następne polecenie.

Wtyczka nie zgaduje obszaru z aktywnej warstwy. Narysowany poligon staje się prostokątem dla modelu
wysokości, a komunikat podaje, którym. Przycinanie w panelu idzie po warstwie obszaru albo po
dowolnej warstwie poligonowej wybranej w drzewie.

Skrypt ustawia obszar bez rysowania: `obszar-json` bierze ramkę z panelu (`{"panel": {"ramka":
{"bbox": [zachód, południe, wschód, północ]}}}`), `{"bbox": [zachód, południe, wschód, północ]}` albo
`{"geojson": <Feature>}` i używa jego zasięgu.

`obszar-jednostka` bierze gminę, powiat, województwo, obręb albo miasto po nazwie, z PRG. Parametr
`przytnij` tnie wskazaną warstwę do tej jednostki w tym samym przebiegu, więc jedno wywołanie daje
warstwę już przyciętą do granicy. Miasto, którego PRG nie ma w warstwie miast, wraca jako gmina.

`rejestr-pobierz` czyta dowolny WFS z rejestru: podaj `usluga` (identyfikator z rejestru) i
opcjonalnie `typy`, a jedno ograniczone, stronicowane żądanie na typ wraca jako warstwa. Tak wchodzą
działki, adresy, osnowy i plany miejscowe z tych powiatów, które publikują WFS.

`dzialki-powiat` kładzie własne EGiB powiatu jako wektorowe działki i budynki, stronicując po cztery
żądania naraz. ULDK nazywa powiat
pod obszarem, rejestr podaje adres WFS tego powiatu, a strony po 1 000 obiektów (`STARTINDEX`) wracają
jako jedna warstwa. Pobranie ogranicza budżet bajtów, nie liczba obiektów.

## Pobieranie

Siedem narzędzi bierze dane WFS po zbiorze: 106 zbiorów mapowych i 162 skorowidze. GDOŚ dokłada 15
typów obszarów chronionych. Cztery narzędzia paczek kładą skorowidz jako warstwę i pobierają pliki,
które wskazują jego obiekty.

Serwer, którego nie ma w katalogach, wchodzi przez **Dodaj usługę z adresu** w menu Rejestr grupy
WMS: wybierz `wms` dla nakładki albo `wfs` dla obiektów, podaj adres usługi, warstwę albo typ i nazwę.
WFS bierze obiekty widoczne na ekranie, więc typ wielkości powiatu nie ściągnie się przypadkiem.

Usługa za kluczem albo hasłem nie idzie tym poleceniem i nie może: RustGIS odmawia wtyczce
zapisanego logowania usługi, komunikatem `plugins can't use a saved web-service connection's login`.
Zrób połączenie w **Home › Add › Data Sources › New Connection** (`basic`, klucz API w nagłówku albo
w parametrze zapytania), zaloguj się raz przez `connection.login` i dodaj warstwę przez Add Service;
warstwa czyta wtedy przez ten login. Własne pobrania wtyczki sięgają tylko publicznych adresów.

| Limit | Wartość |
| --- | --- |
| Próg potwierdzenia | 300 MB domyślnie, w panelu suwak 5 do 500 MB |
| Twardy sufit | 256 MB albo próg, gdy jest wyższy, po potwierdzeniu |
| Jedno polecenie | 30 MB, bo okno czeka, a host zatrzymuje polecenie po 120 s |

Polecenie pobiera najwyżej 30 MB. Większy przebieg należy do narzędzia, które pobiera w tle
z postępem i Anuluj: krajowy przebieg gmin w **Granicach administracyjnych** podaje nazwę narzędzia
zamiast trzymać okno przez minutę (zmierzone 2026-11-22: 2 479 gminy, 59 s). Narzędzie zachowuje
pełny sufit.

Pobranie szacowane powyżej progu zatrzymuje się przed pierwszym bajtem. Odpowiedź podaje rozmiar,
próg i zaznaczenie **Duże pobrania**; ponowne uruchomienie z zaznaczeniem pobiera. Szacunek
bierze się z liczby obiektów podanej przez usługę i jednej próbnej strony, więc to waga danych
usługi, a nie zgadywanie z obszaru. Potwierdzone pobranie kończy się na suficie, czyli na 256 MB
albo na progu, gdy jest wyższy, a komunikat podaje,
gdzie się zatrzymało. Próg, przycinanie do jednostki i ustawienia modelu siedzą w własnych
ustawieniach wtyczki w RustGIS, więc aktualizacja je trzyma, a odinstalowanie kasuje.
Nie ma sufitu obiektów: przebieg ograniczają bajty, więc warstwa drobnych
obiektów bierze ich tyle, ile się zmieści. Działki dla miasta ważą około 9 MB, zmierzone na
Warszawie: 5 248 działek.

Polecenie nie ma formularza z zaznaczeniem, więc model wysokości, pokrycie WCS i pobranie typu
jednostki proszą o drugie naciśnięcie tego samego przycisku w ciągu dwóch minut. Model i pokrycie
najpierw podają rozmiar; pobranie typu waży obiekty usługi przed pierwszym bajtem.

Filtr WFS zwraca całe obiekty, które dotykają obszaru. **Przytnij do warstwy** tnie je wbudowanym
Clipem i zastępuje warstwę wynikiem. Kliknięcie na wstędze otwiera formularz: **Warstwa** to ta
cięta, **Granica** to ta, do której tnie. Oba puste pola tną aktywną warstwę do granicy z panelu,
a potem do warstwy obszaru.

Panel niesie domyślne ustawienia modelu: **Komórka (m)** (1, 5, 10 albo 25), **Wygląd modelu** (lista:
kolory, klasy, cieniowanie), **Teren 3D** i **Skalę terenu** (0 do 20). Trzy przyciski modelu biorą te
wartości, a parametr zmienia jedną z nich na jeden przebieg: `{"rozdzielczosc": 10, "look": "shading",
"terrain": false, "exaggeration": 2}`. Działa dowolna liczba metrów do 50, bo usługa przelicza siatkę
na komórkę podaną w adresie. Trzy przyciski pod suwakami, **Dodaj teren KRON86**,
**Dodaj teren EVRF2007** i **Dodaj powierzchnię NMPT**, uruchamiają `dem-panel`, `dem-panel-evr`
i `dem-panel-nmpt`: te polecenia nie mają formularza, więc jedno kliknięcie dodaje model z wartościami
panelu. **Teren 3D wyłącz** zdejmuje model z podłoża sceny.

Trzy polecenia modelu z wstęgi (`dem`, `dem-evr`, `dem-nmpt`) deklarują formularz, który RustGIS
0.8.0 otwiera na kliknięcie: Obszar, Rozmiar komórki, Wygląd, Teren 3D i Skalę terenu. Uruchom
z formularza niesie ustawienia, więc pyta tylko powyżej progu. Kliknięcie, które nie niesie żadnej
opcji, najpierw waży przebieg i nic nie pobiera.

Duża siatka wysokości czeka na drugie naciśnięcie. Pierwsze waży przebieg w megabajtach i nic nie
pobiera. Drugie, w ciągu 120 s, pobiera. Mała siatka idzie od razu, a pobrana wcześniej liczy się z
pliku w cache.

Duża siatka trwa minuty, a polecenie nie ma postępu ani Anuluj, więc przyciski terenu EVRF2007
i pokrycia NMPT nic nie pobierają. **Pobierz model siatkowy** w grupie Wysokości ściąga siatkę w tle,
z postępem i Anuluj, i zapisuje ją w cache pod nazwą, której szuka przycisk modelu; przycisk doda
zapisaną siatkę od razu. Siatka, której nie ma w cache, wskazuje nazwę narzędzia. Dotyczy to tylko
terenu EVRF2007 i pokrycia NMPT: teren KRON86 przychodzi jako GeoTIFF przez własne pobieranie
aplikacji, więc nie trzyma okna.

Jedno kliknięcie dodaje najwyżej 250 000 komórek siatek ASCII, bo okno czeka na całe dodanie.
Większy przebieg zatrzymuje się przed pierwszym bajtem i podaje komórkę, która się mieści: obszar
14,9 na 7,0 km przy 5 m to 4 172 850 komórek, a 21 m mieści się w limicie. Formularz trzyma pozostałe
pola, więc wystarczy jedno kliknięcie **Uruchom** z grubszą komórką. Teren KRON86 nie ma tego limitu.

### Statystyki stref

`statystyki` kładzie liczby modelu pod warstwą poligonową: średnią, minimum, maksimum, sumę, liczbę
albo odchylenie standardowe każdej strefy, po jednej kolumnie na statystykę. Formularz wybiera
strefy, raster i statystykę; skrypt podaje `{"polygons": "Działki", "raster": "Teren KRON86",
"stats": "mean,min,max"}`.

Silnik czyta obie warstwy w ich własnych układach, więc działki w PL-1992 i model w PL-1992 liczą się
w metrach, bez przeliczania we wtyczce. Powiat działek odpowiada w jednym przebiegu. Warstwa wraca
jako `<strefy>_ZonalStats`, a kolumny noszą nazwę modelu, np. `grid_mean`.

## Pokrycia (WCS)

Osiem pokryć GUGiK wraca jako raster obszaru: trzy serie ortofoto i pięć modeli terenu lub pokrycia.
To surowe produkty usługi, więc komórka idzie za obszarem, a nie za stałym 1 m. Jedno kliknięcie może
trzymać okno 12 s, a wtyczka wybiera najdrobniejszą komórkę, której transfer mieści się w tym
budżecie przy zmierzonej prędkości.

| Polecenie | Pokrycie | Format |
| --- | --- | --- |
| `wcs-orto-standard` | `Orthoimagery_StandardResolution` | GeoTIFF |
| `wcs-orto-hi-res` | `Orthoimagery_High_Resolution` | GeoTIFF |
| `wcs-orto-true` | `True_Orthoimagery` | GeoTIFF |
| `wcs-nmt-kron86` | `DTM_PL-KRON86-NH` | siatka ASCII |
| `wcs-nmt-evrf2007` | `DTM_PL-EVRF2007-NH` | siatka ASCII |
| `wcs-nmt-kron86-tiff` | `DTM_PL-KRON86-NH_TIFF` | GeoTIFF |
| `wcs-nmpt-kron86` | `DSM_PL-KRON86-NH` | siatka ASCII |
| `wcs-nmpt-evrf2007` | `DSM_PL-EVRF2007-NH` | siatka ASCII |

Każde pokrycie potrzebuje obszaru: zaznaczenia na aktywnej warstwie albo warstwy obszaru, tak jak
model wysokości. Obszar, którego środek leży poza zasięgiem pokrycia,
jest odrzucany, a komunikat podaje ten zasięg. `rozdzielczosc` prosi o grubszą komórkę w metrach,
np. `{"service": "Ortofoto hi-res (WCS)", "rozdzielczosc": 0.5}`. Komórka drobniejsza, niż pozwala
budżet, jest odrzucana z podaniem tej, która się mieści, więc model 1 m dla całego województwa nie
zaczyna.

Ortofoto kładzie się jak jest. Model wysokości dostaje wygląd: `colours` domyślnie, `classes` albo
`shading` parametrem `look`. Pokrycia GeoTIFF idą przez pobieranie aplikacji, więc okno żyje. Siatka
ASCII idzie przez wtyczkę, która raz zamienia ją na GeoTIFF float32 z EPSG:2180 w środku, i dodaje
ten plik. Aplikacja czyta raster około dziewięć razy szybciej niż tekst, a cache trzyma 4,9 MB
zamiast 28. Siatka z wartością NODATA zostaje tekstem z plikiem `.prj`. Drugie dodanie tego samego
obszaru czyta GeoTIFF i pomija pobieranie.

Zmierzone 2026-11-10: prostokąt 1 km modelu terenu w GeoTIFF to 4096 × 4096 komórek, 67 MB i 11 s.
Ten sam prostokąt jako siatka ASCII to 1 107 × 1 107 komórek, 24 MB i 12 s, bo tekst kosztuje 19,6
bajta na komórkę, a nie cztery. Siatka 1,2 mln komórek parsuje się w 0,18 s; jej GeoTIFF 4,9 MB
czyta się w 0,02 s.

## Panel

Panel grupuje wszystko, czego potrzebuje jeden przebieg: statusy (widok, obszar, para „warstwa →
granica”), drzewo warstw granicznych z wyszukiwarką, drzewo **Mapa** z trzema korzeniami
(podkłady, pobieranie, rejestr), suwak i zaznaczenie limitu pobrania, katalog i zapisane odpowiedzi.
**Odśwież panel** czyta widok, obszar i katalog od nowa.

## Rejestr usług

`data/eziudp.json` niesie 3 296 adresów. Każdy odpowiedział na prawdziwe żądanie przy budowie:
1 742 WMS od 570 instytucji i 1 554 WFS. Trzy drogi do nich:

- **Panel, drzewo Mapa, korzeń Rejestr EZiUDP:** instytucja, a pod nią jej WMS. Klik kładzie usługę
  jako nakładkę.
- **Wstęga, menu Rejestr:** sześć usług, których katalog nie ma, wszystkie dowiedzione: GIOŚ
  (hałas, powietrze, wody podziemne) oraz własne EGiB Poznania, Wrocławia i Warszawy.
- **Polecenie `zrodla`:** szuka po nazwie zbioru, instytucji i TERYT, także wśród WFS-ów, a
  `{"dodaj": "<id>"}` dodaje jedną usługę.
- **Polecenie `rejestr-widok`:** zawęża rejestr do powiatu pod widokiem mapy, więc szukanie zaczyna
  się tam, gdzie stoi mapa. Parametr `rodzaj` wybiera `wms` albo `wfs`.
- **Polecenia `bdot500` i `gesut`:** gmina albo powiat wybrany w panelu, podany kod albo widok,
  jedno kliknięcie. Polecenie bierze najbliższą usługę z rejestru: gminy, potem powiatu, na końcu
  krajową K-GESUT. Jednostka z samym WFS jest czytana z własnej usługi, w granicach budżetu bajtów.
- **Narzędzie Pobierz z rejestru > Przejazdy:** dziesięć usług przejazdów, z PKP PLK, w jednym
  wyborze.

Narzędzie **Aktualizuj rejestr** czyta rejestr EZiUDP na nowo. Sprawdza tylko adresy, których plik
nie ma, i zapisuje wynik poza paczką. Polecenie `eziudp` pyta rejestr na żywo i prosi o zawężenie,
bo bez filtra rejestr ma 9 MB.

Wody Polskie: `wody-warstwy` wypisuje warstwy usługi z tytułami, a parametr `warstwa` kładzie jedną
warstwę zamiast wszystkich. Tytuły pochodzą z `GetCapabilities` i leżą w `data/wody.json`.

## Wyszukiwania

| Polecenie | Usługa | Co odpowiada |
| --- | --- | --- |
| `geokoduj` | UUG | punkt, ulica, numer i kod dla adresu |
| **Geocode a CSV** (narzędzie) | UUG | warstwa punktowa z pliku CSV, z liczbą adresów, których nie znalazł |
| **Check parcels from a CSV** (narzędzie) | ULDK | warstwa działek z pliku CSV, z liczbą identyfikatorów, których nie znalazł |
| `adres-odwrotnie` | UUG | adres pod środkiem mapy albo pod `lon`, `lat` |
| `wysokosc` | NMT | wysokość w PL-KRON86-NH w punkcie |
| `dzialka-id` | ULDK | granica działki dla identyfikatora |
| `parcel` | ULDK | działka pod środkiem mapy |

## Dla agenta

```text
run_command  plugin:polish-geodata/katalog   {}
run_command  plugin:polish-geodata/zrodla    {"instytucja": "GIOŚ", "rodzaj": "wms"}
run_command  plugin:polish-geodata/mapa      {"panel": {"mapa": "v:bdot"}}
run_command  plugin:polish-geodata/wcs-orto-hi-res  {"service": "Ortofoto hi-res (WCS)", "rozdzielczosc": 1}
run_tool     plugin:polish-geodata/pobierz-granice  {"dane": "A03_Granice_gmin", "obszar": "Obszar pobierania"}
```

Każde polecenie deklaruje swoje argumenty w `params`, więc `rustgis-cli commands` i asystent widzą je bez czytania kodu. `katalog` wypisuje każdą usługę, zbiór i identyfikator, więc agent nie czyta manifestu. Paczka
niesie `skills/polish-geodata/SKILL.md`. Dzięki temu asystent w RustGIS zna polecenia obszaru, limity i
narzędzia pobierania, dopóki wtyczka jest włączona.

## Ograniczenia

- Pobranie nie ma sufitu obiektów: ograniczają je bajty. Przebieg szacowany powyżej progu potwierdzenia zatrzymuje się przed pierwszą stroną: próg to 300 MB, a potwierdzone pobranie kończy się na 300 MB.
- Pokrycie WCS w komórce drobniejszej, niż pozwala jego budżet 12 s, jest odrzucane; komunikat podaje komórkę, która się mieści.
- Przycinanie tnie po poligonach granicy.
- WFS GUGiK odpowiada tylko GML-em. Wtyczka zamienia go lokalnie na GeoJSON.
- Brak geobaz z dane.gov.pl. Narzędzia paczek biorą to, co wskazuje pole `url_do_pobrania`
  w skorowidzu.
- Kafelki LIDAR przychodzą jako `.laz`, które aplikacja czyta jako chmurę punktów w miejscu, widok po
  widoku. Skorowidz jednego roku (2010 do 2026, a 2018 i 2019 w obu układach) jest zbiorem na liście
  narzędzia skorowidzów; narzędzie paczek pobiera wskazane kafelki, a Dodaj dane kładzie kafelek na
  mapie. Masowe dodanie pobranego katalogu to jedyny krok, którego brakuje do polecenia.

## Repozytorium

| Ścieżka | Co to |
| --- | --- |
| `src/` | wtyczka, jeden moduł na temat |
| `data/` | katalogi: usługi, zbiory WFS, pokrycia WCS, Wody, Cartomatic, GDOŚ, PIG, rejestr, wstęga |
| `tools/` | budowniczowie, którzy dowodzą każdy adres zapisany do `data/`, i fuzzer pobierania |
| `packaging/` | pakowacz w Rust, który robi `.rgplugin` |
| `plugin.json` | generowany z `data/` i `tools/manifest.base.json` |

`plugin.json` niesie 256 poleceń, 16 narzędzi i 326 polskich tłumaczeń. Jest generowany, więc
zmieniaj `tools/manifest.base.json`.

```powershell
python tools/manifest.py            # zapisuje plugin.json
python tools/manifest.py --check    # kończy się kodem 1, gdy plugin.json jest nieaktualny
```

## Budowanie

```powershell
cargo test
cargo build --release
cargo run --release -p package -- --allow-missing
python tools/fuzz.py --cases 12 --seed 1 --report D:/Scratch/fuzz.json
```

`tools/fuzz.py` uruchamia prawdziwe pobrania z ziarnem i limitem czasu, więc ten sam przebieg daje
te same przypadki. Klasyfikuje wynik na OK, REFUSED, TIMEOUT i CRASH, a na końcu wypisuje wnioski
o ścieżce pobierania.

Pakowacz pisze `dist\polish-geodata\` (folder dla menedżera wtyczek), `dist\polish-geodata-0.2.1.rgplugin` i
`dist\polish-geodata.json` (wpis do rejestru). Archiwum jest deterministyczne: dwa przebiegi na tych
samych binariach dają ten sam SHA-256.

## Języki

Angielski jest bazą, polski tłumaczeniem, a każdy inny kod języka odpowiada po angielsku.
Tekst interfejsu leży w `i18n.pl`, komunikaty czasu działania w `src/text.rs`, oba kompletne.
Build przerywa się, gdy tekst interfejsu nie ma polskiej wersji albo polska wersja nie pasuje do
żadnego tekstu. Nazwy danych zostają takie, jak je opublikowano, więc „Działki” i „GIOŚ: hałas”
czytają się w obu językach tak samo.

## Źródła

Dane pochodzą z GUGiK ([geoportal.gov.pl](https://www.geoportal.gov.pl)), GDOŚ, PIG, Wód Polskich i
Cartomatic. Każda warstwa niesie instytucję jako atrybucję. Wtyczka czyta publiczne usługi i nie
przepuszcza danych przez własny serwer.
