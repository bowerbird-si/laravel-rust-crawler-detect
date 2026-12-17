<?php

declare(strict_types=1);

// Runs every case in ../cases through jaybizzle/crawler-detect dev-master
// (commit 0a5100bf) and jaybizzle/laravel-crawler-detect v2.1.0, writing
// deterministic fixtures and a manifest.json provenance record to ../fixtures.

require __DIR__ . '/vendor/autoload.php';

use Illuminate\Foundation\Application;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Facade;
use Jaybizzle\CrawlerDetect\CrawlerDetect;
use Jaybizzle\LaravelCrawlerDetect\Facades\LaravelCrawlerDetect as CrawlerFacade;
use Jaybizzle\LaravelCrawlerDetect\LaravelCrawlerDetectServiceProvider;

// Ensure $_SERVER cannot leak ambient CI/host environment into tests that pass
// explicit headers or no headers.
$_SERVER = [];

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

// Remove stale json files in fixtures/ before writing fresh output.
foreach (glob($outDir . '/*.json') ?: [] as $existing) {
    unlink($existing);
}

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true, flags: JSON_THROW_ON_ERROR);
$trackedPackages = [
    'jaybizzle/crawler-detect',
    'jaybizzle/laravel-crawler-detect',
    'laravel/framework',
    'symfony/http-foundation',
];
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    if (in_array($package['name'], $trackedPackages, true)) {
        $versions[$package['name']] = $package['version'];
    }
}
ksort($versions);

$caseFiles = glob($casesDir . '/*.json') ?: [];
sort($caseFiles);

$manifestFiles = [];
$totalCases = 0;

foreach ($caseFiles as $file) {
    $group = basename($file, '.json');
    $casesDoc = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $out = [];
    foreach ($casesDoc['cases'] as $case) {
        $out[] = [
            'id' => $case['id'],
            'in' => $case,
            'out' => dispatch($case),
        ];
    }
    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];
    $fileName = "$group.json";
    file_put_contents(
        "$outDir/$fileName",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
    );
    $manifestFiles[$fileName] = count($out);
    $totalCases += count($out);
}

ksort($manifestFiles);
$manifest = [
    'format_version' => 1,
    'generator' => 'conformance/php/generate.php',
    'php' => PHP_VERSION,
    'packages' => $versions,
    'files' => $manifestFiles,
    'total_cases' => $totalCases,
];
file_put_contents(
    "$outDir/manifest.json",
    json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
);

/**
 * Expand synthetic repeat directives so cases remain compact in JSON.
 *
 * @param mixed $value
 * @return string|null
 */
function resolveString(mixed $value): ?string
{
    if ($value === null) {
        return null;
    }
    if (is_string($value)) {
        return $value;
    }
    if (is_array($value) && isset($value['repeat'])) {
        $prefix = (string) ($value['prefix'] ?? '');
        $char = (string) $value['repeat'];
        $count = (int) ($value['count'] ?? 0);
        $suffix = (string) ($value['suffix'] ?? '');

        return $prefix . str_repeat($char, $count) . $suffix;
    }
    throw new InvalidArgumentException('unsupported string input');
}

/** @param array<string, mixed> $case */
function dispatch(array $case): mixed
{
    return match ($case['fn']) {
        'detect' => runDetect($case),
        'headers' => runHeaders($case),
        'ua_http_headers' => runUaHttpHeaders(),
        'sequence' => runSequence($case),
        'compile_regex' => runCompileRegex($case),
        'laravel_provider' => runLaravelProvider($case),
        'laravel_request_macros' => runLaravelRequestMacros($case),
        default => throw new InvalidArgumentException("unknown fn {$case['fn']}"),
    };
}

/** @param array<string, mixed> $case */
function runDetect(array $case): array
{
    $headers = $case['headers'] ?? null;
    $ctorAgent = array_key_exists('ctor_user_agent', $case) ? resolveString($case['ctor_user_agent']) : null;
    $callAgent = array_key_exists('user_agent', $case) ? resolveString($case['user_agent']) : null;

    $cd = new CrawlerDetect($headers, $ctorAgent);
    $isCrawler = array_key_exists('user_agent', $case)
        ? $cd->isCrawler($callAgent)
        : $cd->isCrawler();

    return [
        'is_crawler' => $isCrawler,
        'matches' => $cd->getMatches(),
        'user_agent' => $cd->getUserAgent(),
    ];
}

/** @param array<string, mixed> $case */
function runHeaders(array $case): array
{
    $headers = $case['headers'] ?? null;
    $cd = new CrawlerDetect($headers);
    $isCrawler = $cd->isCrawler();

    return [
        'is_crawler' => $isCrawler,
        'matches' => $cd->getMatches(),
        'user_agent' => $cd->getUserAgent(),
    ];
}

function runUaHttpHeaders(): array
{
    $cd = new CrawlerDetect([]);

    return [
        'headers' => $cd->getUaHttpHeaders(),
    ];
}

/** @param array<string, mixed> $case */
function runSequence(array $case): array
{
    $headers = $case['headers'] ?? null;
    $ctorAgent = array_key_exists('ctor_user_agent', $case) ? resolveString($case['ctor_user_agent']) : null;
    $cd = new CrawlerDetect($headers, $ctorAgent);

    $steps = [];
    foreach ($case['steps'] as $step) {
        $op = $step['op'];
        if ($op === 'is_crawler') {
            $arg = array_key_exists('user_agent', $step) ? resolveString($step['user_agent']) : null;
            $res = array_key_exists('user_agent', $step) ? $cd->isCrawler($arg) : $cd->isCrawler();
            $steps[] = [
                'op' => $op,
                'is_crawler' => $res,
                'matches' => $cd->getMatches(),
                'user_agent' => $cd->getUserAgent(),
            ];
        } elseif ($op === 'set_http_headers') {
            $cd->setHttpHeaders($step['headers'] ?? null);
            $steps[] = [
                'op' => $op,
                'user_agent' => $cd->getUserAgent(),
            ];
        } elseif ($op === 'set_user_agent') {
            $arg = array_key_exists('user_agent', $step) ? resolveString($step['user_agent']) : null;
            $returned = $cd->setUserAgent($arg);
            $steps[] = [
                'op' => $op,
                'returned' => $returned,
                'user_agent' => $cd->getUserAgent(),
            ];
        } else {
            throw new InvalidArgumentException("unknown step op {$op}");
        }
    }

    return ['steps' => $steps];
}

/** @param array<string, mixed> $case */
function runCompileRegex(array $case): array
{
    $cd = new CrawlerDetect([]);

    return [
        'compiled' => $cd->compileRegex($case['patterns']),
    ];
}

/** @param array<string, mixed> $case */
function runLaravelProvider(array $case): array
{
    $app = new Application();
    $request = Request::create('/', 'GET', [], [], [], $case['server'] ?? []);
    $app->instance('request', $request);

    $provider = new LaravelCrawlerDetectServiceProvider($app);
    $provider->register();
    $provider->boot();

    Facade::clearResolvedInstances();
    Facade::setFacadeApplication($app);

    $resolved = $app->make(CrawlerDetect::class);
    $aliased = $app->make('LaravelCrawlerDetect');

    $facadeIsCrawler = array_key_exists('user_agent', $case)
        ? CrawlerFacade::isCrawler(resolveString($case['user_agent']))
        : CrawlerFacade::isCrawler();

    return [
        'singleton_same_as_alias' => $resolved === $aliased,
        'facade_is_crawler' => $facadeIsCrawler,
        'facade_matches' => CrawlerFacade::getMatches(),
        'facade_user_agent' => CrawlerFacade::getUserAgent(),
        'ua_http_headers_count' => count(CrawlerFacade::getUaHttpHeaders()),
    ];
}

/** @param array<string, mixed> $case */
function runLaravelRequestMacros(array $case): array
{
    $app = new Application();
    $primaryServer = $case['primary_server'] ?? [];
    $primaryRequest = Request::create('/', 'GET', [], [], [], $primaryServer);
    $app->instance('request', $primaryRequest);

    $provider = new LaravelCrawlerDetectServiceProvider($app);
    $provider->register();
    $provider->boot();

    $shared = $app->make(CrawlerDetect::class);
    $sharedInitial = $shared->isCrawler();

    $req1 = Request::create('/', 'GET', [], [], [], $case['request_1_server'] ?? []);
    $req2 = Request::create('/', 'GET', [], [], [], $case['request_2_server'] ?? []);

    $req1Initial = $req1->isCrawler();
    $req1InitialMatches = $req1->crawler()->getMatches();

    $overrideUa = array_key_exists('override_user_agent', $case) ? resolveString($case['override_user_agent']) : null;
    $req1Override = $req1->isCrawler($overrideUa);
    $req1OverrideMatches = $req1->crawler()->getMatches();

    $req1AfterOverride = $req1->isCrawler();
    $req1AfterMatches = $req1->crawler()->getMatches();

    $req2Initial = $req2->isCrawler();
    $req2InitialMatches = $req2->crawler()->getMatches();

    $sharedAfter = $shared->isCrawler();

    return [
        'shared_initial' => $sharedInitial,
        'shared_after' => $sharedAfter,
        'req1_not_same_as_shared' => $req1->crawler() !== $shared,
        'req1_cached_same_instance' => $req1->crawler() === $req1->crawler(),
        'req1_not_same_as_req2' => $req1->crawler() !== $req2->crawler(),
        'req1_initial' => $req1Initial,
        'req1_initial_matches' => $req1InitialMatches,
        'req1_override' => $req1Override,
        'req1_override_matches' => $req1OverrideMatches,
        'req1_after_override' => $req1AfterOverride,
        'req1_after_matches' => $req1AfterMatches,
        'req2_initial' => $req2Initial,
        'req2_initial_matches' => $req2InitialMatches,
    ];
}
