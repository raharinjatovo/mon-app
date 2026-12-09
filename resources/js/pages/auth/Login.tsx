import { Form, Link } from '@inertiajs/react';

import TextField from '../../components/TextField';
import AuthLayout from '../../layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout title="Connexion">
            <Form action="/login" method="post" resetOnError={['password']} className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField label="Email" name="email" type="email" autoComplete="email" error={errors.email} />
                        <TextField
                            label="Mot de passe"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            error={errors.password}
                        />

                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white disabled:opacity-50 dark:bg-[#EDEDEC] dark:text-[#1b1b18]"
                        >
                            {processing ? 'Connexion…' : 'Se connecter'}
                        </button>

                        <p className="text-sm text-[#706f6c] dark:text-[#A1A09A]">
                            Pas encore de compte ?{' '}
                            <Link href="/register" className="font-medium underline underline-offset-4">
                                Créer un compte
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
