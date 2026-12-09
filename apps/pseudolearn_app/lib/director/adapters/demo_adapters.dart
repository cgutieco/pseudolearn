import 'dart:math';
import 'package:supabase/supabase.dart' show AuthClientOptions, AuthFlowType, SupabaseClient;
import '../../composition/local_adapters.dart';
import '../../data/platform/random_identifier_generator.dart';
import '../../domain/model/account/account_deletion_outcome.dart';
import '../../domain/model/account/account_session.dart';
import '../../domain/model/account/auth_method.dart';
import '../../domain/model/account/auth_outcome.dart';
import '../../domain/ports/account_deletion_gateway.dart';
import '../../domain/ports/auth_gateway.dart';
import '../../domain/ports/clock.dart';
import '../../domain/ports/incoming_link_source.dart';
import '../../domain/ports/store_review_prompt.dart';
import '../../domain/ports/text_entry_modality.dart';

final class DemoClock implements Clock {
  final DateTime start;
  final Stopwatch _elapsed = Stopwatch()..start();

  DemoClock(this.start);

  @override
  DateTime now() => start.add(_elapsed.elapsed);
}

final class SilentReviewPrompt implements StoreReviewPrompt {
  const SilentReviewPrompt();

  @override
  Future<void> request() async {}
}

final class ScriptedTextEntry implements TextEntryModality {
  const ScriptedTextEntry();

  @override
  bool get hasOnscreenTextEntry => false;
}

final class SignedOutAuthGateway implements AuthGateway {
  const SignedOutAuthGateway();

  @override
  Future<AccountSession?> restoreSession() async => null;

  @override
  Future<AuthOutcome> signIn(AuthMethod method, {String? email}) async =>
      const Cancelled();

  @override
  Future<AuthOutcome?> completeSignInFromLink(Uri link) async => null;

  @override
  Future<void> signOut() async {}

  @override
  Stream<AccountSession?> sessionChanges() => const Stream.empty();
}

final class UnavailableAccountDeletion implements AccountDeletionGateway {
  const UnavailableAccountDeletion();

  @override
  Future<AccountDeletionOutcome> deleteAccount() async =>
      const AccountDeletionCancelled();
}

final class NoIncomingLinks implements IncomingLinkSource {
  const NoIncomingLinks();

  @override
  Stream<Uri> incomingLinks() => const Stream.empty();
}

LocalAdapters demoAdapters({required DateTime start, required int seed}) =>
    LocalAdapters(
      clock: DemoClock(start),
      identifiers: RandomIdentifierGenerator(Random(seed)),
      reviewPrompt: const SilentReviewPrompt(),
      textEntryModality: const ScriptedTextEntry(),
      supabaseClient: SupabaseClient(
        'https://offline.invalid',
        'offline',
        authOptions: const AuthClientOptions(autoRefreshToken: false, authFlowType: AuthFlowType.implicit),
      ),
      account: const AccountServices(
        authGateway: SignedOutAuthGateway(),
        deletionGateway: UnavailableAccountDeletion(),
        incomingLinks: NoIncomingLinks(),
      ),
    );
