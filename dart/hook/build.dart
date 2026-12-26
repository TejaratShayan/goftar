import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:crypto/crypto.dart';
import 'package:hooks/hooks.dart';

const _version = '0.1.0';
const _releases = 'https://github.com/TejaratShayan/goftar/releases/download/v$_version/';

/// Puts the shared library into the program. It is, in this order:
/// * the file given in the pubspec of the program: `hooks: { user_defines: { goftar: { library: path/to/goftar.dll } } }`;
/// * what Cargo built, when this package is used from its repository;
/// * the library of the release, which is downloaded once and checked.
void main(List<String> arguments) => build(arguments, (input, output) async {
  if (!input.config.buildCodeAssets) return;
  final code = input.config.code;
  final chosen = input.userDefines.path('library');
  final built = input.packageRoot.resolve(_cargoFolder(code)).resolve(code.targetOS.dylibFileName('goftar'));
  final Uri file;
  if (chosen != null) {
    file = chosen;
  } else if (File.fromUri(built).existsSync()) {
    file = built;
  } else {
    file = await _download(code, input.outputDirectoryShared);
  }
  output.dependencies.add(file);
  output.assets.code.add(
    CodeAsset(package: input.packageName, name: 'src/native.dart', linkMode: DynamicLoadingBundled(), file: file),
  );
});

String _cargoFolder(CodeConfig code) =>
    code.targetOS == OS.android ? '../target/android/aarch64-linux-android/release/' : '../target/release/';

Future<Uri> _download(CodeConfig code, Uri folder) async {
  final ending = code.targetOS.dylibFileName('').split('.').last;
  final name = 'goftar-${code.targetOS.name}-${code.targetArchitecture.name}.$ending';
  final kept = File.fromUri(folder.resolve('$_version/$name'));
  if (kept.existsSync()) return kept.uri;
  final sums = String.fromCharCodes(await _get('SHA256SUMS.txt'));
  final line = sums
      .split('\n')
      .map((line) => line.trim().split(RegExp(r'\s+\*?')))
      .where((line) => line.last == name)
      .firstOrNull;
  if (line == null) {
    throw UnsupportedError('Goftar $_version has no library for ${code.targetOS.name} on ${code.targetArchitecture.name}');
  }
  final bytes = await _get(name);
  if (sha256.convert(bytes).toString() != line.first) throw StateError('$name did not arrive whole; build again');
  // Under its final name only when it is complete: another build may look for it now.
  final part = File('${kept.path}.$pid')..createSync(recursive: true);
  await part.writeAsBytes(bytes);
  return (await part.rename(kept.path)).uri;
}

Future<List<int>> _get(String name) async {
  final client = HttpClient()..findProxy = HttpClient.findProxyFromEnvironment;
  try {
    final response = await (await client.getUrl(Uri.parse('$_releases$name'))).close();
    if (response.statusCode != 200) throw HttpException('HTTP ${response.statusCode}', uri: Uri.parse('$_releases$name'));
    return [for (final part in await response.toList()) ...part];
  } finally {
    client.close();
  }
}
