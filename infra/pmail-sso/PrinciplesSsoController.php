<?php

declare(strict_types=1);

namespace App\Controller\Auth;

use App\Entity\User\User;
use Doctrine\DBAL\Connection;
use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\JsonResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\Routing\Attribute\Route;
use Symfony\Component\Security\Http\Attribute\IsGranted;

final class PrinciplesSsoController extends AbstractController
{
    private const string CALLBACK = 'https://principles.me/api/auth/pmail/callback';
    private const string SECRET_FILE = '/run/secrets/principles_sso';
    private const string OPAQUE = '/\A[A-Za-z0-9_-]{43}\z/D';
    private const array PRIVATE_HEADERS = ['Cache-Control' => 'no-store', 'Referrer-Policy' => 'no-referrer'];

    private const string ELIGIBLE = <<<'SQL'
        u.deleted_at IS NULL AND u.deactivated_at IS NULL
        AND lower(u.email) LIKE '%@principles.me'
        AND EXISTS (
            SELECT 1 FROM account a
            WHERE a.usr_id = u.id AND lower(a.email) = lower(u.email)
              AND lower(a.username) = lower(u.email) AND a.mail_enabled
              AND a.incoming_protocol = 'imap' AND a.auth_type = 'password'
              AND lower(a.imap_host) = 'mail.principles.me' AND a.imap_port = 993
        )
        SQL;

    public function __construct(private readonly Connection $db) {}

    #[Route('/principles/authorize', name: 'principles_sso_authorize', methods: ['GET', 'POST'])]
    #[IsGranted('ROLE_USER')]
    public function authorize(Request $request): Response
    {
        if (null === $this->secret()) throw $this->createNotFoundException();
        $user = $this->getUser();
        if (!$user instanceof User || null === $user->id) throw $this->createAccessDeniedException();

        $input = $request->isMethod('POST') ? $request->request : $request->query;
        $state = $input->getString('state');
        $challenge = $input->getString('challenge');
        if (!$this->opaque($state) || !$this->opaque($challenge)) {
            return new Response('Invalid request.', 400, self::PRIVATE_HEADERS);
        }
        $email = $this->db->fetchOne('SELECT lower(u.email) FROM "user" u WHERE u.id = ? AND ' . self::ELIGIBLE, [$user->id]);
        if (!\is_string($email)) {
            return $this->returnToPrinciples(['error' => 'access_denied', 'state' => $state]);
        }
        if (!$request->isMethod('POST')) {
            return $this->render('security/principles_sso.html.twig', [
                'email' => $email, 'state' => $state, 'challenge' => $challenge,
            ], new Response(headers: self::PRIVATE_HEADERS));
        }

        if (!$this->isCsrfTokenValid('principles_sso', $input->getString('_token'))) {
            throw $this->createAccessDeniedException();
        }
        $code = $this->base64url(random_bytes(32));
        $this->db->transactional(function (Connection $db) use ($code, $challenge, $user, $email): void {
            $db->executeStatement('DELETE FROM principles_sso_code WHERE expires_at <= now()');
            $db->insert('principles_sso_code', [
                'code_hash' => hash('sha256', $code),
                'challenge' => $challenge,
                'user_id' => $user->id,
                'email' => $email,
            ]);
        });

        return $this->returnToPrinciples(['code' => $code, 'state' => $state]);
    }

    private function returnToPrinciples(array $query): Response
    {
        // Commit the same-origin form response before navigating to the relying party.
        $url = self::CALLBACK . '?' . http_build_query($query, '', '&', PHP_QUERY_RFC3986);

        return $this->render('security/principles_sso_return.html.twig', ['url' => $url], new Response(headers: self::PRIVATE_HEADERS));
    }

    #[Route('/login/principles/exchange', name: 'principles_sso_exchange', methods: ['POST'])]
    public function exchange(Request $request): Response
    {
        $secret = $this->secret();
        if (null === $secret || !hash_equals('Bearer ' . $secret, $request->headers->get('Authorization', ''))) {
            return new JsonResponse(['error' => 'unauthorized'], 401, self::PRIVATE_HEADERS);
        }
        $body = $request->getContent();
        $payload = \strlen($body) <= 256 ? json_decode($body, true) : null;
        $code = $payload['code'] ?? null;
        $verifier = $payload['verifier'] ?? null;
        if (!$this->opaque($code) || !$this->opaque($verifier)) {
            return new JsonResponse(['error' => 'invalid_code'], 400, self::PRIVATE_HEADERS);
        }

        $identity = $this->db->fetchAssociative(
            'DELETE FROM principles_sso_code c USING "user" u WHERE c.user_id = u.id '
            . 'AND c.code_hash = ? AND c.challenge = ? AND c.expires_at > now() AND c.email = lower(u.email) '
            . 'AND ' . self::ELIGIBLE . ' RETURNING c.user_id, c.email',
            [hash('sha256', $code), $this->base64url(hash('sha256', $verifier, true))],
        );
        if (false === $identity) return new JsonResponse(['error' => 'invalid_code'], 400, self::PRIVATE_HEADERS);

        return new JsonResponse(['subject' => (string) $identity['user_id'], 'email' => $identity['email']], 200, self::PRIVATE_HEADERS);
    }

    private function secret(): ?string
    {
        $value = is_readable(self::SECRET_FILE) ? trim((string) file_get_contents(self::SECRET_FILE)) : '';
        return preg_match('/\A[a-f0-9]{64}\z/D', $value) === 1 ? $value : null;
    }

    private function opaque(mixed $value): bool
    {
        return \is_string($value) && preg_match(self::OPAQUE, $value) === 1;
    }

    private function base64url(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }
}
