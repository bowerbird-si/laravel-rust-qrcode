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

function helperCase(array $case): array
{
    $class = match ($case['helper']) {
        'btc' => SimpleSoftwareIO\QrCode\DataTypes\BTC::class,
        'email' => SimpleSoftwareIO\QrCode\DataTypes\Email::class,
        'geo' => SimpleSoftwareIO\QrCode\DataTypes\Geo::class,
        'phone' => SimpleSoftwareIO\QrCode\DataTypes\PhoneNumber::class,
        'sms' => SimpleSoftwareIO\QrCode\DataTypes\SMS::class,
        'wifi' => SimpleSoftwareIO\QrCode\DataTypes\WiFi::class,
    };
    $input = ['helper' => $case['helper'], 'args' => $case['args']];

    try {
        $helper = new $class();
        $helper->create($case['args']);
        $payload = (string) $helper;
    } catch (Throwable $error) {
        if (empty($case['error'])) {
            throw $error;
        }

        return $input + ['error' => ['class' => get_class($error), 'message' => $error->getMessage()]];
    }

    if (!empty($case['error'])) {
        throw new RuntimeException("Expected PHP error for {$case['id']}");
    }
    return $input + ['payload' => $payload, 'payload_b64' => base64_encode($payload)];
}

function renderCase(array $case): array
{
    $input = $case;
    unset($input['id'], $input['error']);
    try {
        $generator = (new Generator())->format($case['format']);
        if (isset($case['size'])) {
            $generator->size($case['size']);
        }
        if (isset($case['margin'])) {
            $generator->margin($case['margin']);
        }
        if (isset($case['foreground'])) {
            $generator->color(...$case['foreground']);
        }
        if (isset($case['background'])) {
            $generator->backgroundColor(...$case['background']);
        }
        if (isset($case['eye_color'])) {
            $generator->eyeColor(...$case['eye_color']);
        }
        $bytes = $generator->generate($case['text']);
    } catch (Throwable $error) {
        if (empty($case['error'])) {
            throw $error;
        }

        return ['input' => $input, 'error' => ['class' => get_class($error), 'message' => $error->getMessage()]];
    }

    if (!empty($case['error'])) {
        throw new RuntimeException("Expected PHP error for {$case['id']}");
    }
    $size = match ($case['format']) {
        'png' => getimagesizefromstring($bytes),
        'svg' => (static function () use ($bytes) {
            $node = new SimpleXMLElement($bytes);
            return [(int) $node['width'], (int) $node['height']];
        })(),
        'eps' => (static function () use ($bytes) {
            if (!preg_match('/^%%BoundingBox: 0 0 (\d+) (\d+)/m', $bytes, $matches)) {
                throw new RuntimeException('EPS bounding box missing');
            }
            return [(int) $matches[1], (int) $matches[2]];
        })(),
    };
    $samples = [];
    if ($case['format'] === 'png') {
        $image = imagecreatefromstring($bytes);
        foreach ($case['samples'] ?? [] as [$x, $y]) {
            $color = imagecolorsforindex($image, imagecolorat($image, $x, $y));
            $samples[] = [$x, $y, [$color['red'], $color['green'], $color['blue'], $color['alpha']]];
        }
    }

    $result = ['input' => $input, 'width' => $size[0], 'height' => $size[1], 'samples_gd' => $samples];
    if ($case['id'] === 'eps-alpha-red') {
        preg_match_all('/([0-9. ]+) (cmyk|rgb) f/', $bytes, $paints);
        $result['paint_ops'] = array_map('trim', $paints[0]);
    }

    return $result;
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

foreach (['encoding' => 'encodingCase', 'helpers' => 'helperCase', 'render' => 'renderCase'] as $group => $generate) {
    $input = json_decode(file_get_contents("$root/cases/$group.json"), true, flags: JSON_THROW_ON_ERROR);
    $cases = [];
    foreach ($input['cases'] as $case) {
        $cases[] = ['id' => $case['id'], 'out' => $generate($case)];
    }
    $generation = $provenance;
    if ($group === 'render') {
        $generation['extensions'] += ['gd' => GD_VERSION, 'imagick' => Imagick::getVersion()['versionString']];
    }
    $content = ['generated_by' => $generation, 'group' => $group, 'cases' => $cases];
    file_put_contents("$root/fixtures/$group.json",
        json_encode($content, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)."\n");
}
