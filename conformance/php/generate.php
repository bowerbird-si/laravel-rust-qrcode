<?php

declare(strict_types=1);

use BaconQrCode\Common\CharacterSetEci;
use BaconQrCode\Common\ErrorCorrectionLevel;
use BaconQrCode\Encoder\Encoder;
use Composer\InstalledVersions;
use SimpleSoftwareIO\QrCode\Generator;

require __DIR__.'/vendor/autoload.php';

setlocale(LC_ALL, 'C');
date_default_timezone_set('UTC');

function encodingCase(array $case): array
{
    $source = isset($case['source_b64']) ? base64_decode($case['source_b64'], true) : $case['text'];
    $label = $case['encoding'] ?? Encoder::DEFAULT_BYTE_MODE_ECODING;
    $ecc = $case['ecc'] ?? 'L';
    $input = ['source_b64' => base64_encode($source), 'encoding' => $label, 'ecc' => $ecc];

    try {
        $generator = (new Generator())->encoding($label)->errorCorrection($ecc);
        $generator->generate($source);
        $symbol = Encoder::encode($source, ErrorCorrectionLevel::$ecc(), $label);
    } catch (Throwable $error) {
        if (empty($case['error'])) {
            throw $error;
        }

        return $input + ['error' => ['class' => get_class($error), 'message' => $error->getMessage()]];
    }

    if (!empty($case['error'])) {
        throw new RuntimeException("Expected PHP error for {$case['id']}");
    }

    $mode = $symbol->getMode()->name();
    $eci = $mode === 'BYTE' && $label !== Encoder::DEFAULT_BYTE_MODE_ECODING
        ? CharacterSetEci::getCharacterSetEciByName($label)?->getValue()
        : null;
    $segment = match ($mode) {
        'BYTE' => iconv('UTF-8', $label, $source),
        'KANJI' => iconv('UTF-8', 'SHIFT-JIS', $source),
        default => $source,
    };
    $matrix = $symbol->getMatrix();
    $modules = [];
    for ($y = 0; $y < $matrix->getHeight(); ++$y) {
        $row = '';
        for ($x = 0; $x < $matrix->getWidth(); ++$x) {
            $row .= $matrix->get($x, $y);
        }
        $modules[] = $row;
    }

    return $input + [
        'segment_b64' => base64_encode($segment),
        'text' => $source,
        'mode' => strtolower($mode),
        'eci' => $eci,
        'version' => $symbol->getVersion()->getVersionNumber(),
        'mask' => $symbol->getMaskPattern(),
        'modules' => $modules,
    ];
}

$root = dirname(__DIR__);
$packages = [];
foreach (InstalledVersions::getInstalledPackages() as $name) {
    if ($name !== InstalledVersions::getRootPackage()['name']) {
        $packages[$name] = InstalledVersions::getPrettyVersion($name);
    }
}
ksort($packages);
$provenance = [
    'generator' => 'conformance/php/generate.php',
    'format_version' => 1,
    'php' => PHP_VERSION,
    'packages' => $packages,
    'extensions' => ['iconv' => ICONV_VERSION],
];

$input = json_decode(file_get_contents("$root/cases/encoding.json"), true, flags: JSON_THROW_ON_ERROR);
$cases = [];
foreach ($input['cases'] as $case) {
    $cases[] = ['id' => $case['id'], 'out' => encodingCase($case)];
}
$content = ['generated_by' => $provenance, 'group' => 'encoding', 'cases' => $cases];
file_put_contents("$root/fixtures/encoding.json",
    json_encode($content, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)."\n");
