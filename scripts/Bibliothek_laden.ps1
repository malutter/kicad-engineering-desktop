<#
  Footprints, 3D-Modelle und Datenblaetter fuer die eigenen KiCad-Bibliotheken laden
  Quelle: offizielle KiCad-Bibliotheken, Version 10.0.8 (gitlab.com/kicad/libraries)

  Ablage:  <LIBRARY>\footprints\<Widerstand|Kondensator|ELKO>.pretty\<Name>.kicad_mod
           <LIBRARY>\3dmodels\<Widerstand|Kondensator|ELKO>.3dshapes\<Name>.step
  Der 3D-Pfad in jedem Footprint wird auf ${KICAD_LIBRARY}/3dmodels/... umgestellt.

           <LIBRARY>\datasheets\<Bibliothek>\<Datei>.pdf
  Bereits vorhandene Dateien werden uebersprungen.
  Aufruf:  KiCad Engineering Desktop -> Werkzeuge -> Bibliothek laden  [-Force: alles neu laden]
#>
param(
    [string]$LibraryRoot = "",
    [string]$Tag = "10.0.8",
    [switch]$Force
)
$ErrorActionPreference = "Stop"
$KED = [bool]$env:KED_HOST   # true, wenn das Skript aus KiCad Engineering Desktop gestartet wird
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$ProgressPreference = "SilentlyContinue"
$UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36"
# Bibliotheksordner suchen: vom Skriptordner aufwaerts bis zu einem Ordner mit "symbols" und "footprints"
function Find-LibraryRoot([string]$Start) {
    $d = $Start
    while ($d) {
        if ((Test-Path (Join-Path $d "symbols")) -and (Test-Path (Join-Path $d "footprints"))) { return $d }
        $p = Split-Path $d -Parent; if ($p -eq $d) { break }; $d = $p
    }
    throw "Bibliotheksordner nicht gefunden (Ordner mit 'symbols' und 'footprints'). Bitte -LibraryRoot angeben."
}
if (-not $LibraryRoot) { $LibraryRoot = Find-LibraryRoot $PSScriptRoot }
$LibraryRoot = (Resolve-Path $LibraryRoot).Path

# Zielbibliothek;KiCad-Quellbibliothek;Footprint
$List = @"
Widerstand;Resistor_SMD;R_0402_1005Metric
Widerstand;Resistor_SMD;R_0603_1608Metric
Kondensator;Capacitor_SMD;C_0201_0603Metric
Kondensator;Capacitor_SMD;C_0402_1005Metric
Kondensator;Capacitor_SMD;C_0603_1608Metric
Kondensator;Capacitor_SMD;C_0805_2012Metric
Kondensator;Capacitor_SMD;C_1206_3216Metric
Kondensator;Capacitor_SMD;C_1210_3225Metric
ELKO;Capacitor_SMD;CP_Elec_10x10
ELKO;Capacitor_SMD;CP_Elec_10x12.5
ELKO;Capacitor_SMD;CP_Elec_6.3x5.9
ELKO;Capacitor_SMD;CP_Elec_6.3x7.7
ELKO;Capacitor_SMD;CP_Elec_6.3x9.9
ELKO;Capacitor_THT;CP_Radial_D12.5mm_P5.00mm
ELKO;Capacitor_Tantalum_SMD;CP_EIA-2012-12_Kemet-R
ELKO;Capacitor_Tantalum_SMD;CP_EIA-3216-18_Kemet-A
ELKO;Capacitor_Tantalum_SMD;CP_EIA-3528-21_Kemet-B
Ferrit;Inductor_SMD;L_0402_1005Metric
Ferrit;Inductor_SMD;L_0603_1608Metric
Ferrit;Inductor_SMD;L_0805_2012Metric
Microcontroller;Package_QFP;TQFP-32_7x7mm_P0.8mm
Microcontroller;Package_DFN_QFN;QFN-56-1EP_7x7mm_P0.4mm_EP3.2x3.2mm
Microcontroller;RF_Module;ESP32-S3-WROOM-1
Microcontroller;Package_QFP;LQFP-48_7x7mm_P0.5mm
Diode;Diode_SMD;D_SOD-523
Diode;Package_TO_SOT_SMD;SOT-23
Diode;Diode_SMD;D_SMA
LED;LED_SMD;LED_0805_2012Metric
Transistor;Package_SON;Diodes_PowerDI3333-8
Transistor;Package_TO_SOT_SMD;SOT-23
Transistor;Package_TO_SOT_SMD;SOT-323_SC-70
Transistor;Package_TO_SOT_SMD;TDSON-8-1
Transistor;Package_TO_SOT_SMD;TO-252-2
Taster;Button_Switch_SMD;SW_SPST_TS-1088-xR020
Taster;Button_Switch_SMD;SW_SPST_SKQG_WithoutStem
Taktgeber;Crystal;Crystal_SMD_2016-4Pin_2.0x1.6mm
Taktgeber;Crystal;Crystal_SMD_3215-2Pin_3.2x1.5mm
"@ -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object {
    $p = $_.Split(";"); [pscustomobject]@{ Lib = $p[0]; Src = $p[1]; Name = $p[2] }
}

# ---- 3D-Modelle fuer selbst erstellte Footprints ---------------------------
# Zielbibliothek;KiCad-Quellbibliothek;Modellname
$Models = @"
Shunt;Resistor_SMD;R_2512_6332Metric
Shunt;Resistor_SMD;R_1206_3216Metric
Sicherung;Fuse;Fuse_1206_3216Metric
Sicherung;Resistor_SMD;R_1812_4532Metric
Sicherung;Resistor_SMD;R_2816_7142Metric
Sicherung;Fuse;Fuseholder_Cylinder-5x20mm_Stelvio-Kontek_PTF78_Horizontal_Open
Ferrit;Inductor_SMD;L_1812_4532Metric
Steckverbinder;Connector_PinHeader_2.54mm;PinHeader_1x15_P2.54mm_Vertical
Steckverbinder;Connector_PinHeader_2.54mm;PinHeader_1x10_P2.54mm_Vertical
Steckverbinder;Connector_PinHeader_2.54mm;PinHeader_1x20_P2.54mm_Vertical
LED;LED_SMD;LED_0603_1608Metric
Diode;Diode_SMD;D_SOD-123
Diode;Diode_SMD;D_SMB
Spannungsregler;Package_TO_SOT_SMD;SOT-223
Taktgeber;Crystal;Crystal_SMD_3225-4Pin_3.2x2.5mm
Peripherie;Package_DFN_QFN;QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm
Microcontroller;Package_DFN_QFN;QFN-64-1EP_9x9mm_P0.5mm_EP4.1x4.1mm
Microcontroller;Package_DFN_QFN;UQFN-20-1EP_3x3mm_P0.4mm_EP1.85x1.85mm
Microcontroller;Package_DFN_QFN;QFN-40-1EP_5x5mm_P0.4mm_EP3.6x3.6mm
Microcontroller;Package_DFN_QFN;QFN-48-1EP_7x7mm_P0.5mm_EP5.15x5.15mm
"@ -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object {
    $p = $_.Split(";"); [pscustomobject]@{ Lib = $p[0]; Src = $p[1]; Name = $p[2] }
}
# ---- Datenblaetter ------------------------------------------------------------
# Bibliothek;Dateiname;LCSC-Nummer (Link wird bei LCSC nachgeschlagen);oder direkte URL
$Sheets = @"
Shunt;JIERR_JER_Series.pdf;C49164682;
Shunt;FOJAN_FRM_Series.pdf;;https://atta.szlcsc.com/upload/public/pdf/source/20250318/B4C09002C8DC74BCF1D4A68CC841189C.pdf
Sicherung;LUTE_1206L_Series.pdf;C7542958;
Sicherung;TECHFUSE_mSMD_Series.pdf;C70120;
Sicherung;TECHFUSE_mSMD050-60V_C70113.pdf;C70113;
Sicherung;JDTfuse_ASMD1812_Series.pdf;C2982282;
Sicherung;LUTE_1812L_Series.pdf;C52748011;
Sicherung;LUTE_2920L_Series.pdf;C19078763;
Sicherung;XFCN_PTF-77_C717030.pdf;C717030;
Sicherung;XFCN_XF-508P-B-B_C19727305.pdf;C19727305;
Ferrit;TDK_MMZ1005Y102CT000.pdf;C275428;
Ferrit;muRata_BLM18BD601SN1D.pdf;C88976;
Ferrit;INPAQ_MCB1608S102CBP.pdf;C19633888;
Ferrit;TAI-TECH_FCM1608KF-601T05.pdf;C133937;
Ferrit;TAI-TECH_HCB1608KF-601T10.pdf;C304318;
Ferrit;TAI-TECH_HCB1608KF-331T20.pdf;C356973;
Ferrit;TAI-TECH_HCB1608KF-121T30.pdf;C353920;
Ferrit;TAI-TECH_HCB2012KF-121T50.pdf;C304323;
Ferrit;YJYCOIN_YI453215U121-8R0T.pdf;C2858475;
Batterie;TE_BAT-HLD-001_C7501066.pdf;C7501066;
Batterie;MPD_BU2032SM-JJ-GTR_C7091834.pdf;;https://memoryprotectiondevices.com/datasheets/BU2032SM-JJ-GTR/BU2032SM-JJ-GTR-datasheet.pdf
Batterie;Harwin_S8421-45R_C5185176.pdf;C5185176;
Microcontroller;Microchip_ATmega48A-88PA-168PA-328P.pdf;C14877;
Microcontroller;RaspberryPi_RP2040_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/3dad1d8f987a4e00bfc677055df1f959.pdf
Microcontroller;RaspberryPi_RP2350_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/d9dc3877138a5b13602731f094292602.pdf
Microcontroller;Microchip_ATmega128RFA1_Summary.pdf;;https://datasheet.lcsc.com/datasheet/pdf/266921217491eb8a3e1b0711f8df20f9.pdf
Microcontroller;Espressif_ESP32-S3-WROOM-1_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/24a44651a4767a6582addcdaa9cab2ca.pdf
Microcontroller;Microchip_SAMD21_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/661e1a88ab579f2dcc9d312d06a268f7.pdf
Microcontroller;Microchip_SAMD51_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/9793a584e47269a20b87364d41b6eaa9.pdf
Microcontroller;ST_STM32F030x4-6-8-C.pdf;;https://datasheet.lcsc.com/datasheet/pdf/0b3c6fcf7c0ecdc3674d9b3d60f99465.pdf
Microcontroller;Microchip_ATtiny416-816.pdf;;https://datasheet.lcsc.com/datasheet/pdf/87e502d7d44a78215f86d1270de986b0.pdf
Microcontroller;Espressif_ESP32-C61_Datasheet_CN.pdf;;https://datasheet.lcsc.com/datasheet/pdf/44ef8c487e974a66f820acf7517d6427.pdf
Microcontroller;Microchip_SAMC20-C21_Datasheet.pdf;;https://datasheet.lcsc.com/datasheet/pdf/7ca0693ab79435b34d08da2f9e2ec965.pdf
Steckverbinder;HRO_TYPE-C-31-M-12_C165948.pdf;C165948;
Steckverbinder;XFCN_PZ254V-11-15P_C22465875.pdf;C22465875;
Steckverbinder;XFCN_PZ254V-11-10P_C492409.pdf;C492409;
Steckverbinder;XFCN_PZ254V-11-20P_C22465880.pdf;C22465880;
Steckverbinder;SHOUHAN_AF180-ZJB13.7_C456015.pdf;C456015;
Steckverbinder;SHOUHAN_AF-SS-JB17.6_C456021.pdf;C456021;
Steckverbinder;SHOUHAN_10.0-QHHTZB6.3_C668591.pdf;C668591;
Steckverbinder;XUNPU_USB-303WSD-BRY_C2895028.pdf;C2895028;
Steckverbinder;HongCheng_HC-USB3.0-L142-ZP_C7501878.pdf;C7501878;
Steckverbinder;SHOUHAN_HDMI-19PIN-043_C2858275.pdf;C2858275;
Steckverbinder;FOXCONN_3VD51203-3D6A-7H_C2761456.pdf;C2761456;
Steckverbinder;MOLEX_105450-0101_C134092.pdf;;https://www.molex.com/content/dam/molex/molex-dot-com/products/automated/en-us/salesdrawingpdf/105/105450/1054500101_sd.pdf
Steckverbinder;TE_63849-1_C86469.pdf;C86469;
Taster;XKB_TS-1187A-B-A-B_C318884.pdf;C318884;
Taster;Hroparts_K2-1102SP-C4SC-04_C127509.pdf;C127509;
Taster;ALPS_SKRPACE010_C139797.pdf;C139797;
Taster;ALPS_SKRPARE010_C341730.pdf;C341730;
Taster;XUNPU_TS-1088-AR02016_C720477.pdf;C720477;
Taster;ALPS_SKQGAKE020_C388858.pdf;C388858;
Taster;ALPS_SKPMBHE010_C115350.pdf;C115350;
Taster;SHOUHAN_TS36CA-0.6_C2906288.pdf;C2906288;
LED;KENTO_KT-0603R_C2286.pdf;C2286;
LED;KENTO_KT-0603O_C111340.pdf;C111340;
LED;KENTO_KT-0603Y_C2287.pdf;C2287;
LED;KENTO_KT-0603G_C12624.pdf;C12624;
LED;KENTO_KT-0603B_C2288.pdf;C2288;
LED;HONGLITRONIC_HL-PST-1608H233W_C219227.pdf;C219227;
LED;HONGLITRONIC_HL-PSC-2012H233W_C219231.pdf;C219231;
LED;YONGYU_SZYY0805R_C434431.pdf;C434431;
LED;YONGYU_SZYY0805O_C434437.pdf;C434437;
LED;YONGYU_SZYY0805Y_C434436.pdf;C434436;
LED;YONGYU_SZYY0805G_C434432.pdf;C434432;
LED;YONGYU_SZYY0805B_C434433.pdf;C434433;
LED;YONGYU_SZYY0805W_C434434.pdf;C434434;
LED;OSRAM_GW-JTLMS1.EM_C17218423.pdf;C17218423;
LED;OSRAM_GW-JTLMS3.CM_C32784026.pdf;C32784026;
LED;OSRAM_GW-JTLMS3.EM_C32188056.pdf;C32188056;
LED;YONGYU_SZYY1209GBR-A_C3029074.pdf;C3029074;
LED;YONGYU_SZYY1616BRG_C3029078.pdf;C3029078;
LED;TUOZHAN_S4-3528RGBTA-A_C2827321.pdf;C2827321;
LED;NATIONSTAR_FM-3510RGBA-SG_C727903.pdf;C727903;
Diode;JSCJ_B5819W_C8598.pdf;C8598;
Diode;TECHPUBLIC_ESD5Z5V0_C2827704.pdf;C2827704;
Diode;DIODES_SDM10U45-7_C150997.pdf;C150997;
Diode;TECHPUBLIC_RB521S30_C53340910.pdf;C53340910;
Diode;RO_BAS40_C7502685.pdf;C7502685;
Diode;RO_BAS40-04_C7502688.pdf;C7502688;
Diode;RO_BAS40-05_C7502689.pdf;C7502689;
Diode;BORN_BAS40-06_C7461130.pdf;C7461130;
Diode;RO_SS14_C7420316.pdf;C7420316;
Diode;RO_SS34_C7420365.pdf;C7420365;
Diode;LRC_SM540BF_C383319.pdf;C383319;
Transistor;MDD_2N7002K_C414015.pdf;C414015;
Transistor;JSMSEMI_SI2302-2.3A-JSM_C5296725.pdf;C5296725;
Transistor;RO_HL3400_C22469448.pdf;C22469448;
Transistor;DIODES_DMG7430LFG-7_C212330.pdf;C212330;
Transistor;AOS_AON7246E_C3277811.pdf;C3277811;
Transistor;HL_20N06D_C7543835.pdf;C7543835;
Transistor;AOS_AON7544_C315567.pdf;C315567;
Transistor;MDD_MDD50N03D_C5357578.pdf;C5357578;
Transistor;AOS_AON6354_C404363.pdf;C404363;
Transistor;AOS_AON6144_C133142.pdf;C133142;
Transistor;AOS_AON6512_C485679.pdf;C485679;
Transistor;RO_HL2303_C7420345.pdf;C7420345;
Transistor;RO_HL3401_C22469449.pdf;C22469449;
Transistor;Nexperia_NX3008PBKW_C455036.pdf;C455036;
Transistor;AOS_AOD403_C28969.pdf;C28969;
Transistor;AOS_AONR21357_C431196.pdf;C431196;
Transistor;AOS_AO3401A_C15127.pdf;C15127;
Spannungsregler;AMS_AMS1117_C6187.pdf;C6187;
Taktgeber;YXC_X322516MLB4SI_C13738.pdf;C13738;
Taktgeber;SCTF_SX3M7.3728B10F20TNN_C7431331.pdf;C7431331;
Taktgeber;SCTF_SX3M14.7456M20F30TNN_C2901566.pdf;C2901566;
Taktgeber;SCTF_SX3M25.000M20F30TNN_C2901575.pdf;C2901575;
Taktgeber;SCTF_SX3M50.000M20F30TNN_C2901592.pdf;C2901592;
Taktgeber;Murata_CSTNE8M00G520000R0_C907975.pdf;;https://datasheet.lcsc.com/datasheet/pdf/b7932744e3f76c805b8e74beb3e15d37.pdf
Taktgeber;Murata_CSTNE16M0V53C000R0_C882606.pdf;;https://datasheet.lcsc.com/datasheet/pdf/48672a9db326cf82dbd10f9e497ed9c1.pdf
Taktgeber;Murata_CSTNE20M0V530000R0_C882604.pdf;;https://datasheet.lcsc.com/datasheet/pdf/a7d303a5c3ae6bbda3728db2ba10950b.pdf
Taktgeber;Murata_CSTCR7M37G53-R0_C337886.pdf;;https://datasheet.lcsc.com/datasheet/pdf/6ac64a0ac92994edebf056660024c865.pdf
Taktgeber;YXC_YSX211SL_Series.pdf;;https://datasheet.lcsc.com/datasheet/pdf/03f32cc3dfdcdfc9fffa8449db791193.pdf
Taktgeber;TOGNJING_XTM2016_Series.pdf;;https://datasheet.lcsc.com/datasheet/pdf/fb9cdf0764a7fd64af68f813a9470953.pdf
Taktgeber;YXC_YSO110TR_OT20168MJBA4SL_C2831375.pdf;;https://datasheet.lcsc.com/datasheet/pdf/b336a5b52993e15e0134a8f3d7decec7.pdf
Taktgeber;YXC_XKXGI-SUA-32.768K_C5213671.pdf;;https://datasheet.lcsc.com/datasheet/pdf/9c4953c4f5db0fe8f1ca74319d40a024.pdf
Taktgeber;YXC_X32258MOB4SI_C2682775.pdf;;https://datasheet.lcsc.com/datasheet/pdf/55cc440413c171e448b6351b146536e5.pdf
Taktgeber;YXC_YSX321SL_Series.pdf;;https://datasheet.lcsc.com/datasheet/pdf/a84bd8d530dd46e4b0f6d0ee59d8a89c.pdf
Peripherie;FTDI_FT232R_C14090.pdf;C14090;
Widerstand;UNI-ROYAL_0402WGF_C25905.pdf;C25905;
"@ -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object {
    $p = $_.Split(";"); [pscustomobject]@{ Lib = $p[0]; File = $p[1]; Lcsc = $p[2]; Url = $p[3] }
}
# ---- Fortschrittsanzeige ------------------------------------------------------
# Gesamtzahl und Spaltenbreite werden aus den drei Listen berechnet und stimmen
# deshalb automatisch, wenn Eintraege hinzukommen oder wegfallen.
$Total = $List.Count + $Models.Count + $Sheets.Count
$W = "$Total".Length
$script:n = 0
function Get-Label([string]$Kind, [string]$Text) {
    $script:n++
    return ("[{0}/{1}] {2,-3} {3}" -f "$script:n".PadLeft($W), $Total, $Kind, $Text)
}
Write-Host ("{0} Eintraege: {1} Footprints, {2} 3D-Modelle, {3} Datenblaetter" -f $Total, $List.Count, $Models.Count, $Sheets.Count)
Write-Host ""

function Get-Text([string]$Url) {
    $tmp = [IO.Path]::GetTempFileName()
    try {
        Invoke-WebRequest -Uri $Url -OutFile $tmp -UserAgent $UA -UseBasicParsing -TimeoutSec 60
        return [IO.File]::ReadAllText($tmp, [Text.Encoding]::UTF8)
    } finally { Remove-Item -ErrorAction SilentlyContinue $tmp }
}

$fail = @()
foreach ($e in $List) {
    $label = Get-Label "FP" ("{0}\{1}" -f $e.Lib, $e.Name)
    $fpDir = Join-Path $LibraryRoot ("footprints\" + $e.Lib + ".pretty")
    $mdDir = Join-Path $LibraryRoot ("3dmodels\" + $e.Lib + ".3dshapes")
    New-Item -ItemType Directory -Force -Path $fpDir, $mdDir | Out-Null
    $fpOut = Join-Path $fpDir ($e.Name + ".kicad_mod")
    $mdOut = Join-Path $mdDir ($e.Name + ".step")
    $fpPath = [uri]::EscapeDataString(($e.Src + ".pretty/" + $e.Name + ".kicad_mod"))
    $mdPath = [uri]::EscapeDataString(($e.Src + ".3dshapes/" + $e.Name + ".step"))
    $fpUrl = "https://gitlab.com/api/v4/projects/kicad%2Flibraries%2Fkicad-footprints/repository/files/" + $fpPath + "/raw?ref=" + $Tag
    $mdUrl = "https://gitlab.com/api/v4/projects/kicad%2Flibraries%2Fkicad-packages3D/repository/files/" + $mdPath + "/raw?ref=" + $Tag
    $url = $fpUrl
    try {
        if ($Force -or -not (Test-Path $fpOut)) {
            $t = Get-Text $fpUrl
            if (-not $t.StartsWith("(footprint")) { throw "kein Footprint" }
            $t = $t -replace '\$\{KICAD\d*_3DMODEL_DIR\}/[A-Za-z_]+\.3dshapes/', ('${KICAD_LIBRARY}/3dmodels/' + $e.Lib + '.3dshapes/')
            [IO.File]::WriteAllText($fpOut, $t, (New-Object Text.UTF8Encoding $false))
        }
        if ($Force -or -not (Test-Path $mdOut)) {
            $url = $mdUrl
            $tmp = $mdOut + ".part"
            Invoke-WebRequest -Uri $mdUrl -OutFile $tmp -UserAgent $UA -UseBasicParsing -TimeoutSec 120
            $h = [IO.File]::ReadAllText($tmp).Substring(0, 13)
            if ($h -ne "ISO-10303-21;") { Remove-Item $tmp; throw "kein STEP-Modell" }
            Move-Item -Force $tmp $mdOut
        }
        Write-Host "$label  OK" -ForegroundColor Green
    } catch {
        Write-Host "$label  FEHLER: $($_.Exception.Message)" -ForegroundColor Red
        Write-Host "      $url" -ForegroundColor DarkGray
        $fail += $e
    }
    Start-Sleep -Milliseconds 200
}
# ---- 3D-Modelle laden (Liste siehe oben) ---------------------------------
foreach ($e in $Models) {
    $label = Get-Label "3D" ("{0}\{1}" -f $e.Lib, $e.Name)
    $mdDir = Join-Path $LibraryRoot ("3dmodels\" + $e.Lib + ".3dshapes")
    New-Item -ItemType Directory -Force -Path $mdDir | Out-Null
    $mdOut = Join-Path $mdDir ($e.Name + ".step")
    $url = "https://gitlab.com/api/v4/projects/kicad%2Flibraries%2Fkicad-packages3D/repository/files/" + [uri]::EscapeDataString(($e.Src + ".3dshapes/" + $e.Name + ".step")) + "/raw?ref=" + $Tag
    try {
        if ($Force -or -not (Test-Path $mdOut)) {
            $tmp = $mdOut + ".part"
            Invoke-WebRequest -Uri $url -OutFile $tmp -UserAgent $UA -UseBasicParsing -TimeoutSec 120
            if ([IO.File]::ReadAllText($tmp).Substring(0, 13) -ne "ISO-10303-21;") { Remove-Item $tmp; throw "kein STEP-Modell" }
            Move-Item -Force $tmp $mdOut
        }
        Write-Host "$label  OK" -ForegroundColor Green
    } catch {
        Write-Host "$label  FEHLER: $($_.Exception.Message)" -ForegroundColor Red
        Write-Host "      $url" -ForegroundColor DarkGray
        $fail += $e
    }
}

# ---- Datenblaetter laden (Liste siehe oben) ---------------------------------
# PDF laden: curl.exe (bricht nach 90 s sicher ab), sonst Invoke-WebRequest
function Save-Pdf([string]$Url, [string]$OutFile) {
    if (Test-Path $OutFile) { Remove-Item -Force $OutFile }
    $curl = Get-Command curl.exe -ErrorAction SilentlyContinue
    if ($curl) {
        & $curl.Source -L -s -f --connect-timeout 15 --max-time 90 -A $UA `
            -H "Accept: application/pdf,*/*;q=0.8" -H "Accept-Language: de-DE,de;q=0.9,en;q=0.8" -o $OutFile $Url
        if ($LASTEXITCODE -ne 0) {
            if (Test-Path $OutFile) { Remove-Item -Force $OutFile }
            throw ("Download fehlgeschlagen oder Zeitueberschreitung (curl-Code {0}); PDF bitte im Browser oeffnen und manuell speichern" -f $LASTEXITCODE)
        }
    } else {
        Invoke-WebRequest -Uri $Url -OutFile $OutFile -UserAgent $UA -UseBasicParsing -TimeoutSec 60
    }
}
foreach ($e in $Sheets) {
    $label = Get-Label "PDF" ("{0}\{1}" -f $e.Lib, $e.File)
    $dir = Join-Path $LibraryRoot ("datasheets\" + $e.Lib)
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $out = Join-Path $dir $e.File
    $url = $e.Url
    try {
        if ($Force -or -not (Test-Path $out)) {
            if (-not $url) {
                $html = Get-Text ("https://www.lcsc.com/datasheet/" + $e.Lcsc + ".pdf")
                $m = [regex]::Match($html, 'https://datasheet\.lcsc\.com/datasheet/pdf/[0-9a-f]+\.pdf')
                if (-not $m.Success) { throw "PDF-Link bei LCSC nicht gefunden" }
                $url = $m.Value
            }
            $tmp = $out + ".part"
            Save-Pdf $url $tmp
            $fs = [IO.File]::OpenRead($tmp); $b = New-Object byte[] 4; [void]$fs.Read($b, 0, 4); $fs.Close()
            if ([Text.Encoding]::ASCII.GetString($b) -ne "%PDF") { Remove-Item $tmp; throw "keine PDF-Datei" }
            Move-Item -Force $tmp $out
        }
        Write-Host "$label  OK" -ForegroundColor Green
    } catch {
        Write-Host "$label  FEHLER: $($_.Exception.Message)" -ForegroundColor Red
        Write-Host "      $url" -ForegroundColor DarkGray
        $fail += $e
    }
}

Write-Host ""
Write-Host ("Fertig: {0} von {1} Eintraegen ok, {2} Fehler" -f ($Total - $fail.Count), $Total, $fail.Count)
if (-not $KED -and $Host.Name -eq "ConsoleHost") { try { Write-Host "Taste druecken zum Schliessen ..."; [void][Console]::ReadKey($true) } catch {} }
if ($fail.Count) { exit 1 }
