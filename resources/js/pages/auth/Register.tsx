import { Form, Link } from '@inertiajs/react';

import TextField from '../../components/TextField';
import AuthLayout from '../../layouts/AuthLayout';

export default function Register() {
    return (
        <AuthLayout title="Créer un compte">
            <Form
                action="/register"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <TextField label="Nom" name="name" autoComplete="name" error={errors.name} />
                        <TextField label="Email" name="email" type="email" autoComplete="email" error={errors.email} />
                        <TextField
                            label="Mot de passe"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            error={errors.password}
                        />
                        <TextField
                            label="Confirmer le mot de passe"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            error={errors.password_confirmation}
                        />

                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white disabled:opacity-50 dark:bg-[#EDEDEC] dark:text-[#1b1b18]"
                        >
                            {processing ? 'Création…' : 'Créer mon compte'}
                        </button>

                        <p className="text-sm text-[#706f6c] dark:text-[#A1A09A]">
                            Déjà inscrit ?{' '}
                            <Link href="/login" className="font-medium underline underline-offset-4">
                                Se connecter
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
